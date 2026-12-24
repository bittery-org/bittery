# JNA and UniFFI find their classes, fields and callbacks by name.
-dontwarn java.awt.*
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }
-keep class com.bittery.mobile.core.ffi.** { *; }
# Rust calls these by name to ask Android about a certificate.
-keep, includedescriptorclasses class org.rustls.platformverifier.** { *; }
