// SPDX-License-Identifier: GPL-3.0-or-later
//! Run in fresh processes to avoid timing OnceLock cache hits.
use dungeon_render::viewmodel::fps_viewmodel_triangle_count;

fn main() -> Result<(), dungeon_render::viewmodel::ViewmodelError> {
    let now = std::time::Instant::now();
    let count = fps_viewmodel_triangle_count()?;
    println!("{} {}", now.elapsed().as_nanos(), count);
    Ok(())
}
