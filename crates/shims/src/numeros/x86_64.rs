// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// O registrador em que o `long double` do Android vai: xmm0 a xmm7.
pub use std::arch::x86_64::__m128i as LongoEmRegistrador;
