//! The ways of drawing that a system offers, such as DirectX 12, Vulkan and OpenGL on Windows. The window library takes
//! the one that looks best and ends when that one fails, so the next one is tried here.

use eframe::wgpu::{Backend, Backends};

/// Opens the window with one of these. `open` says why it did not go, and which one failed, if it was one of them: then it
/// is tried again without that one. When none works, the first reason is the one that counts.
pub fn first_that_opens<E>(
    mut left: Backends,
    mut open: impl FnMut(Backends) -> Result<(), (E, Option<Backend>)>,
) -> Result<(), E> {
    let mut first = None;
    loop {
        let Err((why, failed)) = open(left) else {
            return Ok(());
        };
        let why = first.take().unwrap_or(why);
        let failed = failed.map_or(Backends::empty(), Backends::from);
        if !left.intersects(failed) || failed.contains(left) {
            return Err(why);
        }
        left.remove(failed);
        first = Some(why);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A computer that offers these, best first, of which only `works` does.
    fn tries(left: Backends, offers: &[Backend], works: &[Backend]) -> (Vec<Backend>, bool) {
        let mut tried = vec![];
        let opened = first_that_opens(left, |left| {
            let one = offers.iter().find(|b| left.contains((**b).into()));
            let one = *one.ok_or(("nothing is left", None))?;
            tried.push(one);
            let went = works.contains(&one);
            went.then_some(()).ok_or(("this one fails", Some(one)))
        });
        assert!(opened.is_ok() || opened == Err("this one fails"));
        (tried, opened.is_ok())
    }

    #[test]
    fn the_next_one_is_tried_when_one_fails() {
        use Backend::{Dx12, Gl, Vulkan};
        let all = Backends::PRIMARY | Backends::GL;
        let offers = [Dx12, Vulkan, Gl];
        assert_eq!(tries(all, &offers, &offers), (vec![Dx12], true));
        assert_eq!(
            tries(all, &offers, &[Vulkan, Gl]),
            (vec![Dx12, Vulkan], true)
        );
        assert_eq!(tries(all, &offers, &[Gl]), (vec![Dx12, Vulkan, Gl], true));
        assert_eq!(tries(all, &offers, &[]), (vec![Dx12, Vulkan, Gl], false));
        // Whoever has chosen one with WGPU_BACKEND gets that one or none.
        assert_eq!(tries(Backends::DX12, &offers, &[Gl]), (vec![Dx12], false));
    }

    #[test]
    fn another_mistake_is_not_tried_again() {
        let mut times = 0;
        let opened = first_that_opens(Backends::all(), |_| {
            times += 1;
            Err(("no such folder", None))
        });
        assert_eq!((opened, times), (Err("no such folder"), 1));
    }
}
