//! Windows keeps phones and cameras for a program of its own, which
//! libgphoto2 cannot go through: none is seen there so far.

use std::io::Read;

use super::{Device, DeviceFile, Plugged, Who};
use crate::{Error, Result};

pub fn plugged() -> Result<Vec<Plugged>> {
    Ok(Vec::new())
}

/// A device opened over USB: there is never one.
pub enum Usb {}

impl Usb {
    pub fn open(plugged: &Plugged) -> Result<Usb> {
        Err(Error::Device(format!(
            "{} cannot be read on Windows yet",
            plugged.model
        )))
    }
}

impl Device for Usb {
    fn who(&self) -> Result<Who> {
        match *self {}
    }

    fn folders(&self, _folder: &str) -> Result<Vec<String>> {
        match *self {}
    }

    fn files(&self, _folder: &str) -> Result<Vec<DeviceFile>> {
        match *self {}
    }

    fn exif_part(&self, _file: &DeviceFile) -> Result<Vec<u8>> {
        match *self {}
    }

    fn read<'a>(&'a self, _file: &DeviceFile) -> Result<Box<dyn Read + 'a>> {
        match *self {}
    }

    fn still_holds(&self, _file: &DeviceFile) -> Result<bool> {
        match *self {}
    }

    fn delete(&self, _file: &DeviceFile) -> Result<()> {
        match *self {}
    }
}
