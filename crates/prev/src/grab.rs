//! Dragging a page or a picture to move the view over it.

/// A drag under way. Where the view goes comes from where the drag began
/// rather than from step to step, so nothing the view does in between, such
/// as stopping at an edge, moves the content from under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grab {
    /// Where the pointer took hold, in the view.
    from: (f32, f32),
    /// Where the view was then, in the content.
    view: (f32, f32),
    pointer: (f32, f32),
}

impl Grab {
    pub fn new(pointer: (f32, f32), view: (f32, f32)) -> Self {
        Self {
            from: pointer,
            view,
            pointer,
        }
    }

    /// Where the view goes with the pointer at `pointer`, though it may be
    /// past the content's edge.
    pub fn drag(&mut self, pointer: (f32, f32)) -> (f32, f32) {
        self.pointer = pointer;
        (
            self.view.0 + self.from.0 - pointer.0,
            self.view.1 + self.from.1 - pointer.1,
        )
    }

    /// Something else, such as a zoom with the keyboard, put the view at
    /// `view`: the drag goes on from there.
    pub fn moved(&mut self, view: (f32, f32)) {
        *self = Self::new(self.pointer, view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_follows_from_where_the_drag_began() {
        let mut grab = Grab::new((100.0, 100.0), (40.0, 500.0));
        assert_eq!(grab.drag((90.0, 80.0)), (50.0, 520.0));
        // Past the edge and back again.
        assert_eq!(grab.drag((300.0, 80.0)), (-160.0, 520.0));
        assert_eq!(grab.drag((100.0, 100.0)), (40.0, 500.0));
    }

    #[test]
    fn a_view_moved_meanwhile_does_not_jump_back() {
        let mut grab = Grab::new((100.0, 100.0), (0.0, 500.0));
        grab.drag((100.0, 90.0));
        grab.moved((0.0, 1000.0));
        assert_eq!(grab.drag((100.0, 90.0)), (0.0, 1000.0));
        assert_eq!(grab.drag((100.0, 80.0)), (0.0, 1010.0));
    }
}
