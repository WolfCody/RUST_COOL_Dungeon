// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded two-contact search, run only when Dzek commits to his next move.
//! Everything here is a forecast based on observed movement. No controls,
//! random draws, animation changes or damage are issued by the search.
use super::*;

impl Strike {
    pub(super) fn travel_speed(self) -> f32 {
        match self.wind {
            WIND_DASH => 18.,
            WIND_THRUST => 11.,
            WIND_CROSS | WIND_REAP | WIND_CURSE | WIND_WAVE | WIND_CROWN | WIND_SPIN
            | WIND_CLAWS | WIND_FALL | WIND_FANG => 0.,
            WIND_CRESCENT => 5.4,
            _ => 1.7,
        }
    }
}

fn predict(pos: Vec2, v: Vec2, t: f32) -> Vec2 {
    Vec2::new(
        (pos.x + v.x * t).clamp(0.22, 31.78),
        (pos.y + v.y * t).clamp(0.22, 29.78),
    )
}

impl RedMoonBoss {
    pub(super) fn warning_time(&self, s: Strike) -> f32 {
        let delay = if s.wind == WIND_SLAM {
            self.counters * 0.1
        } else {
            0.
        };
        // Different late-phase cadences are expressed using the persisted
        // windup duration, never by moving a contact outside its pose.
        let cadence = if self.phase >= 3
            && matches!(s.wind, WIND_SLAM | WIND_CRESCENT | WIND_FALL | WIND_REAP)
            && self.read.weighted(DuelRead::PARRIED) >= 1.25
        {
            0.13 + 0.08 * (self.decisions & 1) as f32
        } else {
            0.
        };
        s.warning + delay + cadence - 0.06 * (self.combat_tier() - 1) as f32
    }

    pub(super) fn feint_sign(&self) -> f32 {
        // Step across a habitual escape lane. The three observations stay
        // unchanged through the entire feint, even if the player reverses.
        match self.read_side() {
            v if v != 0. => v,
            _ if self.decisions & 1 == 0 => 1.,
            _ => -1.,
        }
    }

    // Forecast a lunge from an already committed direction. This uses the
    // actual step, separation radius, court boundary and contact functions.
    fn projected_hit(&mut self, s: Strike, target: Vec2) -> bool {
        self.player = target;
        let travel = s.travel_speed() * self.cut_duration(s) * s.contact;
        let remaining = (direction(self.pos, target).length() - 0.92).max(0.);
        self.step(travel.min(remaining), 0., 1.);
        self.contact(s) > 0
    }

    fn second_cut(&self, previous: Strike, escape: Vec2) -> f32 {
        if self.combo + 1 >= self.combo_limit() {
            return 0.;
        }
        let mut best: f32 = 0.;
        // The wolf can recommit only after recovery. Consider a close sweep,
        // an area denial spin and two gap closers, never a second spell.
        let reset = self.cut_duration(previous) * (1. - previous.contact);
        let candidates = [
            MOVES[0], MOVES[3], MOVES[2], MOVES[7], MOVES[9], MOVES[11], MOVES[12], MOVES[14],
        ];
        let count = if self.phase >= 3 { candidates.len() } else { 4 };
        for s in candidates.into_iter().take(count) {
            if s.wind == previous.wind {
                continue;
            }
            let mut next = *self;
            let eta = reset + self.warning_time(s) + self.cut_duration(s) * s.contact;
            let aim = direction(self.pos, predict(self.player, escape, eta * 0.70));
            next.yaw = aim.y.atan2(aim.x);
            if next.projected_hit(s, predict(self.player, escape, eta)) {
                best = best.max(1. / (0.6 + eta));
            }
        }
        best
    }

    pub(super) fn hunt_score(&self, s: Strike) -> f32 {
        let delta = direction(self.pos, self.player);
        let range = delta.length().max(0.1);
        let pace = self.velocity.length();
        if pace < 0.35 && self.read_side() == 0. && !self.practiced(DuelRead::RETREAT) {
            return 0.;
        }
        let eta = self.warning_time(s) + self.cut_duration(s) * s.contact;
        let mut wind = *self;
        wind.yaw = delta.y.atan2(delta.x);
        if s.wind == WIND_CRESCENT {
            wind.step(0., 0.94 * self.feint_sign(), 1.);
        }
        let aim = direction(wind.pos, predict(self.player, self.velocity, eta.min(0.85)));
        wind.yaw = aim.y.atan2(aim.x);

        // At the tell the operator can continue, brake, peel off on either
        // side, close under the crown, or retreat. A repeated escape gets
        // extra weight. Walking into a wall buys no fictitious distance.
        let speed = pace.clamp(3.1, 5.2);
        let v = Vec2::new(delta.x * speed / range, delta.y * speed / range);
        let learned = self.read_side();
        let options = [
            (self.velocity, 4.),
            (Vec2::new(0., 0.), 1.),
            (
                Vec2::new(-v.y, v.x),
                1. + self.habit_weight(DuelRead::LEFT) + 3. * learned.max(0.),
            ),
            (
                Vec2::new(v.y, -v.x),
                1. + self.habit_weight(DuelRead::RIGHT) + 3. * (-learned).max(0.),
            ),
            (v, 1. + self.habit_weight(DuelRead::RETREAT)),
            (Vec2::new(-v.x, -v.y), 1.),
        ];
        let reaction = eta.min(0.23);
        let seen = predict(self.player, self.velocity, reaction);
        let mut sum = 0.;
        let mut weight = 0.;
        for (escape, chance) in options {
            let mut sim = wind;
            let target = predict(seen, escape, eta - reaction);
            let hit = sim.projected_hit(s, target);
            let value = if hit {
                1.
            } else {
                0.52 * sim.second_cut(s, escape)
            };
            sum += value * chance;
            weight += chance;
        }
        (sum / weight - 0.5) * (6. + self.combat_tier() as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_forecast_uses_older_reads_and_actual_combo_limit() {
        let mut b = RedMoonBoss::new();
        b.pos = Vec2::new(10., 10.);
        b.player = Vec2::new(14., 10.);
        b.phase = 3;
        for response in [
            DuelRead::RETREAT,
            DuelRead::RETREAT,
            DuelRead::RETREAT,
            DuelRead::HIT,
            DuelRead::HIT,
            DuelRead::RETREAT,
        ] {
            b.read.observe(WIND_DASH, response);
        }
        assert!(!b.practiced(DuelRead::RETREAT));
        assert_eq!(b.hunt_score(MOVES[7]), 0.);
        b.phase = 4;
        assert!(b.practiced(DuelRead::RETREAT));
        assert_ne!(b.hunt_score(MOVES[7]), 0.);
        assert_eq!(b.combo_limit(), 4);
        b.combo = 2;
        b.player = Vec2::new(11.5, 10.);
        assert!(b.second_cut(MOVES[0], Vec2::default()) > 0.);
        b.read.observe(WIND_SLASH, DuelRead::PARRIED);
        b.read.observe(WIND_SLASH, DuelRead::PARRIED);
        assert_eq!(b.combo_limit(), 3);
        assert_eq!(b.second_cut(MOVES[0], Vec2::default()), 0.);
        assert_eq!(b.hp, MAX_HP);
    }

    #[test]
    fn pressure_has_to_cover_a_real_escape_and_the_second_attack_needs_a_combo() {
        let mut b = RedMoonBoss::new();
        b.pos = Vec2::new(10., 10.);
        b.player = Vec2::new(15., 10.);
        b.velocity = Vec2::new(3., 0.);
        b.phase = 2;
        assert!(b.hunt_score(MOVES[7]) > b.hunt_score(MOVES[2]));
        assert!(b.second_cut(MOVES[0], Vec2::new(0., 0.)) > 0.);
        b.combo = 1;
        assert_eq!(b.second_cut(MOVES[0], Vec2::new(0., 0.)), 0.);
        let open = b.hunt_score(MOVES[2]);
        b.pos.x = 26.7;
        b.player.x = 31.7;
        assert!(b.hunt_score(MOVES[2]) > open);
        assert_eq!(b.player.x, 31.7);
    }

    #[test]
    fn catch_the_inward_dodge_but_leave_the_crown_eye_safe() {
        let mut b = RedMoonBoss::new();
        b.phase = 2;
        b.pos = Vec2::new(10., 10.);
        b.player = Vec2::new(14., 10.);
        b.velocity = Vec2::new(-3., 0.);
        assert!(b.hunt_score(MOVES[2]) > b.hunt_score(MOVES[8]));
        b.decide();
        assert_ne!(b.action, WIND_CROWN);
        b.read.observe(WIND_THRUST, DuelRead::RIGHT);
        b.read.observe(WIND_DASH, DuelRead::RIGHT);
        assert_eq!(b.feint_sign(), -1.);
    }
}
