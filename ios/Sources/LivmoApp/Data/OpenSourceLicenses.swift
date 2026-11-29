import Foundation

struct OpenSourceLibrary: Identifiable {
    var id: String { name }
    let name: String
    let author: String
    let license: String
    let url: String
    let notice: String
}

enum OpenSourceLicenses {
    static let all: [OpenSourceLibrary] = [
        OpenSourceLibrary(
            name: "Livmo (livmo-core & livmo-ffi)",
            author: "livmo contributors",
            license: "MIT License",
            url: "https://opensource.org/license/mit",
            notice: """
            Copyright (c) 2026 livmo contributors

            Permission is hereby granted, free of charge, to any person obtaining a copy \
            of this software and associated documentation files (the "Software"), to deal \
            in the Software without restriction, including without limitation the rights \
            to use, copy, modify, merge, publish, distribute, sublicense, and/or sell \
            copies of the Software, and to permit persons to whom the Software is \
            furnished to do so, subject to the following conditions:

            The above copyright notice and this permission notice shall be included in all \
            copies or substantial portions of the Software.

            THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR \
            IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, \
            FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
            """
        ),
        OpenSourceLibrary(
            name: "UniFFI (uniffi-rs)",
            author: "Mozilla",
            license: "MPL-2.0",
            url: "https://github.com/mozilla/uniffi-rs",
            notice: """
            This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. \
            If a copy of the MPL was not distributed with this file, you can obtain one at \
            https://mozilla.org/MPL/2.0/.
            """
        ),
        OpenSourceLibrary(
            name: "uuid-rs",
            author: "The uuid-rs Project Developers",
            license: "Apache-2.0 OR MIT",
            url: "https://github.com/uuid-rs/uuid",
            notice: "Dual-licensed under the Apache License, Version 2.0 or the MIT License at your option."
        ),
        OpenSourceLibrary(
            name: "thiserror",
            author: "David Tolnay",
            license: "MIT OR Apache-2.0",
            url: "https://github.com/dtolnay/thiserror",
            notice: "Dual-licensed under the Apache License, Version 2.0 or the MIT License at your option."
        ),
    ]
}
