use mime::Mime;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Rank {
    None,
    Fallback,
    Preferred,
}

pub trait Viewer: Send + Sync {
    fn id(&self) -> &'static str;
    fn supports(&self, mime: &Mime, path: &Path) -> Rank;
}

pub struct Registry {
    viewers: Vec<Box<dyn Viewer>>,
}

impl Registry {
    pub fn new() -> Self {
        Self {
            viewers: Vec::new(),
        }
    }

    pub fn register(&mut self, viewer: Box<dyn Viewer>) {
        self.viewers.push(viewer);
    }

    pub fn select(&self, mime: &Mime, path: &Path) -> Option<(&'static str, Rank)> {
        let mut best: Option<(usize, Rank)> = None;
        for (i, viewer) in self.viewers.iter().enumerate() {
            let rank = viewer.supports(mime, path);
            if rank == Rank::None {
                continue;
            }
            match best {
                Some((_, best_rank)) if rank <= best_rank => {}
                _ => best = Some((i, rank)),
            }
        }
        best.map(|(i, rank)| (self.viewers[i].id(), rank))
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}
