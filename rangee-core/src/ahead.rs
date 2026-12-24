//! Reads files one after the other ahead of the one who wants them, so that
//! a memory card goes on giving its files while the drive takes them.

use std::fs::File;
use std::io::{self, Read};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use crate::hash::CHUNK_SIZE;

/// How many pieces of [`CHUNK_SIZE`] wait in memory at most.
const PIECES_AHEAD: usize = 64;

/// What the reading thread hands over: the bytes of a file in order, then
/// how its reading ended.
enum Piece {
    Bytes(Vec<u8>),
    End(io::Result<()>),
}

/// Where the files read ahead come out, in the order they were asked for.
/// Each is read like a file, after a call to `next_file`.
pub(crate) struct Ahead {
    pieces: Receiver<Piece>,
    piece: Vec<u8>,
    taken: usize,
    /// The file at hand was read to its end, or could not be.
    ended: bool,
    untouched: bool,
}

/// The end of [`Ahead`] that reads: to be run in a thread of its own, which
/// ends once everything is read or the other end is dropped.
pub(crate) struct Reader {
    files: Vec<PathBuf>,
    pieces: SyncSender<Piece>,
}

pub(crate) fn read_ahead(files: Vec<PathBuf>) -> (Reader, Ahead) {
    let (sender, receiver) = sync_channel(PIECES_AHEAD);
    (
        Reader {
            files,
            pieces: sender,
        },
        Ahead {
            pieces: receiver,
            piece: Vec::new(),
            taken: 0,
            ended: true,
            untouched: false,
        },
    )
}

impl Reader {
    pub(crate) fn run(self) {
        for file in &self.files {
            let mut wanted = true;
            let end = File::open(file).and_then(|mut file| {
                loop {
                    let mut piece = Vec::with_capacity(CHUNK_SIZE);
                    let read = Read::by_ref(&mut file)
                        .take(CHUNK_SIZE as u64)
                        .read_to_end(&mut piece)?;
                    if read == 0 {
                        return Ok(());
                    }
                    if self.pieces.send(Piece::Bytes(piece)).is_err() {
                        wanted = false;
                        return Ok(());
                    }
                }
            });
            // Nobody waits for the files any more: the import ended early.
            if !wanted || self.pieces.send(Piece::End(end)).is_err() {
                return;
            }
        }
    }
}

impl Ahead {
    /// Goes to the next file, past what is left of the one at hand.
    pub(crate) fn next_file(&mut self) {
        while !self.ended {
            // An error of the file left behind is nobody's concern.
            let _ = self.receive();
        }
        self.piece.clear();
        self.taken = 0;
        self.ended = false;
        self.untouched = true;
    }

    /// Whether nothing of the file at hand was read yet: what was read once
    /// is not handed over again.
    pub(crate) fn is_untouched(&self) -> bool {
        self.untouched
    }

    fn receive(&mut self) -> io::Result<()> {
        self.taken = 0;
        self.piece.clear();
        match self.pieces.recv() {
            Ok(Piece::Bytes(piece)) => {
                self.piece = piece;
                Ok(())
            }
            Ok(Piece::End(end)) => {
                self.ended = true;
                end
            }
            Err(_) => {
                self.ended = true;
                Err(io::Error::other("no more files are read ahead"))
            }
        }
    }
}

impl Read for Ahead {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.untouched = false;
        if self.taken == self.piece.len() && !self.ended {
            self.receive()?;
        }
        let given = buffer.len().min(self.piece.len() - self.taken);
        buffer[..given].copy_from_slice(&self.piece[self.taken..self.taken + given]);
        self.taken += given;
        Ok(given)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn read_whole(ahead: &mut Ahead) -> io::Result<Vec<u8>> {
        ahead.next_file();
        let mut content = Vec::new();
        ahead.read_to_end(&mut content).map(|_| content)
    }

    #[test]
    fn files_come_out_whole_and_in_order_whatever_was_left_of_the_one_before() {
        let dir = tempfile::tempdir().unwrap();
        let long: Vec<u8> = (0..3 * CHUNK_SIZE + 17).map(|n| (n % 251) as u8).collect();
        let contents = [long.clone(), Vec::new(), b"short".to_vec(), long];
        let paths: Vec<PathBuf> = (0..contents.len())
            .map(|n| dir.path().join(n.to_string()))
            .collect();
        for (path, content) in paths.iter().zip(&contents) {
            std::fs::write(path, content).unwrap();
        }
        let (reader, mut ahead) = read_ahead(paths);
        thread::scope(|scope| {
            scope.spawn(|| reader.run());
            // The first is left after a few bytes.
            ahead.next_file();
            assert!(ahead.is_untouched());
            ahead.read_exact(&mut [0u8; 10]).unwrap();
            assert!(!ahead.is_untouched());
            for content in &contents[1..] {
                assert!(read_whole(&mut ahead).unwrap() == *content);
            }
        });
    }

    #[test]
    fn a_file_that_cannot_be_read_is_an_error_and_the_next_one_still_comes() {
        let dir = tempfile::tempdir().unwrap();
        let there = dir.path().join("there");
        std::fs::write(&there, "content").unwrap();
        let (reader, mut ahead) = read_ahead(vec![dir.path().join("missing"), there]);
        thread::scope(|scope| {
            scope.spawn(|| reader.run());
            let error = read_whole(&mut ahead).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::NotFound);
            assert_eq!(read_whole(&mut ahead).unwrap(), b"content");
        });
    }

    #[test]
    fn reading_ends_when_nobody_wants_the_files_any_more() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("long");
        std::fs::write(&path, vec![0u8; (PIECES_AHEAD + 5) * CHUNK_SIZE]).unwrap();
        let (reader, ahead) = read_ahead(vec![path]);
        thread::scope(|scope| {
            // Were the thread to wait for ever, this scope would not end.
            scope.spawn(|| reader.run());
            drop(ahead);
        });
    }
}
