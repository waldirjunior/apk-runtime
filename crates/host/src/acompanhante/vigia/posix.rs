// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que identifica uma pasta no POSIX.

use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// O número da pasta no disco, que outra no mesmo lugar não tem.
pub fn numero(pasta: &Path) -> io::Result<(u64, u64)> {
    fs::metadata(pasta).map(|m| (m.dev(), m.ino()))
}
