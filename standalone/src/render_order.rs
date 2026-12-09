use crate::{GridPos, IsoProjection};

/// An entity's presentation data for one depth-sorted draw list.
///
/// The stable ID is a deterministic tie-breaker; it is not a gameplay ID
/// requirement and does not affect simulation state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderItem {
    pub stable_id: u64,
    pub cell: GridPos,
    pub elevation: f32,
    /// Lower layer values are drawn first when foot positions are equal.
    pub layer: i16,
}

/// Sort objects back-to-front by projected foot position, then by explicit
/// layer and stable ID. This function changes only the supplied draw list.
pub fn sort_back_to_front(items: &mut [RenderItem], projection: &IsoProjection) {
    items.sort_by(|left, right| {
        let left_foot = projection.project(left.cell, left.elevation).y;
        let right_foot = projection.project(right.cell, right.elevation).y;

        left_foot
            .total_cmp(&right_foot)
            .then_with(|| left.layer.cmp(&right.layer))
            .then_with(|| left.stable_id.cmp(&right.stable_id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScreenPoint;

    fn projection() -> IsoProjection {
        IsoProjection::new(
            ScreenPoint { x: 0.0, y: 0.0 },
            64.0,
            32.0,
            8.0,
        )
        .unwrap()
    }

    #[test]
    fn draw_order_uses_projected_foot_then_layer_then_stable_id() {
        let mut items = [
            RenderItem {
                stable_id: 9,
                cell: GridPos::new(0, 2),
                elevation: 0.0,
                layer: 0,
            },
            RenderItem {
                stable_id: 8,
                cell: GridPos::new(1, 0),
                elevation: 0.0,
                layer: 1,
            },
            RenderItem {
                stable_id: 4,
                cell: GridPos::new(1, 0),
                elevation: 0.0,
                layer: 0,
            },
            RenderItem {
                stable_id: 3,
                cell: GridPos::new(1, 0),
                elevation: 0.0,
                layer: 0,
            },
        ];

        sort_back_to_front(&mut items, &projection());

        assert_eq!(
            items.iter().map(|item| item.stable_id).collect::<Vec<_>>(),
            vec![3, 4, 8, 9]
        );
    }

    #[test]
    fn elevation_moves_the_foot_toward_the_front_of_the_draw_list() {
        let mut items = [
            RenderItem {
                stable_id: 1,
                cell: GridPos::new(0, 0),
                elevation: 0.0,
                layer: 0,
            },
            RenderItem {
                stable_id: 2,
                cell: GridPos::new(0, 0),
                elevation: 2.0,
                layer: 0,
            },
        ];

        sort_back_to_front(&mut items, &projection());
        assert_eq!(items[0].stable_id, 2);
        assert_eq!(items[1].stable_id, 1);
    }
}
