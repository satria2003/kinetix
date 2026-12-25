//! # Sistem Riwayat Undo / Redo (`history.rs`)
//!
//! Menyimpan snapshot `Scene` sebelum sebuah aksi/transaksi dimulai sehingga
//! pengguna dapat menekan `Ctrl+Z` (Undo) dan `Ctrl+Y` / `Ctrl+Shift+Z` (Redo) kapan saja.

use crate::scene::Scene;

const MAX_HISTORY_STEPS: usize = 64;

#[derive(Debug, Default)]
pub struct History {
    undo_stack: Vec<Scene>,
    redo_stack: Vec<Scene>,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mencatat keadaan `Scene` sebelum dimodifikasi.
    pub fn push_snapshot(&mut self, current_scene: &Scene) {
        if self.undo_stack.len() >= MAX_HISTORY_STEPS {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(current_scene.clone());
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, scene: &mut Scene) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(scene.clone());
            *scene = prev;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self, scene: &mut Scene) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(scene.clone());
            *scene = next;
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
