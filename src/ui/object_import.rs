use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    thread,
};

use crate::{obj_loader::ObjLoadError, poly_mesh::PolyMesh};

pub struct ObjectImporter {
    pending: Option<PendingImport>,
}

struct PendingImport {
    path: PathBuf,
    receiver: Receiver<Result<PolyMesh, ObjLoadError>>,
}

pub enum ImportPoll {
    Idle,
    Pending,
    Finished {
        path: PathBuf,
        result: Box<Result<PolyMesh, ObjLoadError>>,
    },
    WorkerFailed {
        path: PathBuf,
    },
}

impl ObjectImporter {
    pub fn new() -> Self {
        Self { pending: None }
    }

    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn start(&mut self, path: impl AsRef<Path>) {
        let path = path.as_ref().to_path_buf();
        let worker_path = path.clone();
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(crate::obj_loader::ObjLoader::load_model(&worker_path));
        });
        self.pending = Some(PendingImport { path, receiver });
    }

    pub fn poll(&mut self) -> ImportPoll {
        let Some(pending) = &self.pending else {
            return ImportPoll::Idle;
        };
        match pending.receiver.try_recv() {
            Ok(result) => {
                let path = pending.path.clone();
                self.pending = None;
                ImportPoll::Finished {
                    path,
                    result: Box::new(result),
                }
            }
            Err(mpsc::TryRecvError::Empty) => ImportPoll::Pending,
            Err(mpsc::TryRecvError::Disconnected) => {
                let path = pending.path.clone();
                self.pending = None;
                ImportPoll::WorkerFailed { path }
            }
        }
    }
}

impl Default for ObjectImporter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::Duration};
    use tempfile::tempdir;

    #[test]
    fn background_import_reports_success() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("triangle.obj");
        fs::write(&path, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let mut importer = ObjectImporter::new();
        importer.start(&path);
        for _ in 0..100 {
            match importer.poll() {
                ImportPoll::Finished { result, .. } => {
                    assert!(result.is_ok());
                    return;
                }
                ImportPoll::Pending => thread::sleep(Duration::from_millis(2)),
                ImportPoll::Idle => panic!("import unexpectedly became idle"),
                ImportPoll::WorkerFailed { .. } => panic!("worker disconnected"),
            }
        }
        panic!("import did not finish");
    }
}
