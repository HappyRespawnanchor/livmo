package com.livmo.app.data

data class OpenSourceLibrary(
    val name: String,
    val author: String,
    val license: String,
    val url: String,
    val notice: String,
)

object OpenSourceLicenses {
    val all: List<OpenSourceLibrary> = listOf(
        OpenSourceLibrary(
            name = "Livmo (livmo-core & livmo-ffi)",
            author = "livmo contributors",
            license = "MIT License",
            url = "https://opensource.org/license/mit",
            notice = """
                Copyright (c) 2026 livmo contributors

                Permission is hereby granted, free of charge, to any person obtaining a copy
                of this software and associated documentation files (the "Software"), to deal
                in the Software without restriction, including without limitation the rights
                to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
                copies of the Software, and to permit persons to whom the Software is
                furnished to do so, subject to the following conditions:

                The above copyright notice and this permission notice shall be included in all
                copies or substantial portions of the Software.

                THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
                IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
                FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
            """.trimIndent(),
        ),
        OpenSourceLibrary(
            name = "UniFFI (uniffi-rs)",
            author = "Mozilla",
            license = "MPL-2.0",
            url = "https://github.com/mozilla/uniffi-rs",
            notice = """
                This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
                If a copy of the MPL was not distributed with this file, you can obtain one at
                https://mozilla.org/MPL/2.0/.
            """.trimIndent(),
        ),
        OpenSourceLibrary(
            name = "Java Native Access (JNA)",
            author = "JNA Contributors",
            license = "LGPL-2.1-or-later OR Apache-2.0",
            url = "https://github.com/java-native-access/jna",
            notice = """
                Licensed under the Apache License, Version 2.0 or the GNU Lesser General Public
                License, Version 2.1 or later (https://www.apache.org/licenses/LICENSE-2.0).
            """.trimIndent(),
        ),
        OpenSourceLibrary(
            name = "Jetpack Compose & Material 3",
            author = "The Android Open Source Project",
            license = "Apache-2.0",
            url = "https://developer.android.com/jetpack/compose",
            notice = """
                Copyright (C) The Android Open Source Project

                Licensed under the Apache License, Version 2.0 (the "License");
                you may not use this file except in compliance with the License.
                You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0.
            """.trimIndent(),
        ),
        OpenSourceLibrary(
            name = "AndroidX Core / Activity / Lifecycle",
            author = "The Android Open Source Project",
            license = "Apache-2.0",
            url = "https://developer.android.com/jetpack/androidx",
            notice = """
                Copyright (C) The Android Open Source Project

                Licensed under the Apache License, Version 2.0 (the "License");
                you may not use this file except in compliance with the License.
                You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0.
            """.trimIndent(),
        ),
        OpenSourceLibrary(
            name = "Kotlin & Kotlinx Coroutines",
            author = "JetBrains s.r.o.",
            license = "Apache-2.0",
            url = "https://github.com/Kotlin/kotlinx.coroutines",
            notice = """
                Copyright 2010-2025 JetBrains s.r.o. and Kotlin Programming Language contributors.

                Licensed under the Apache License, Version 2.0 (the "License");
                you may not use this file except in compliance with the License.
            """.trimIndent(),
        ),
        OpenSourceLibrary(
            name = "uuid-rs",
            author = "The uuid-rs Project Developers",
            license = "Apache-2.0 OR MIT",
            url = "https://github.com/uuid-rs/uuid",
            notice = """
                Dual-licensed under the Apache License, Version 2.0 or the MIT License
                at your option.
            """.trimIndent(),
        ),
        OpenSourceLibrary(
            name = "thiserror",
            author = "David Tolnay",
            license = "MIT OR Apache-2.0",
            url = "https://github.com/dtolnay/thiserror",
            notice = """
                Dual-licensed under the Apache License, Version 2.0 or the MIT License
                at your option.
            """.trimIndent(),
        ),
    )
}
