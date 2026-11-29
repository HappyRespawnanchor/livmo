# JNA & UniFFI bindings
-keep class com.sun.jna.** { *; }
-keepclassmembers class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.Library { *; }
-keep class * implements com.sun.jna.Structure { *; }
-keep class * implements com.sun.jna.Callback { *; }
-keep class uniffi.livmo_ffi.** { *; }
-keepclassmembers class uniffi.livmo_ffi.** { *; }

-dontwarn com.sun.jna.**
-dontwarn java.awt.**
-dontwarn javax.naming.**
