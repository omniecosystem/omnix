# Native entry points and callback signatures are resolved by name in JNI.
-keep class xyz.omniecosystem.omnix.NativeBindings { *; }
-keep interface xyz.omniecosystem.omnix.NativeEventCallback { *; }
-keep interface xyz.omniecosystem.omnix.NativeAgentEventCallback { *; }
-keep interface xyz.omniecosystem.omnix.NativeToolCallback { *; }
-keepclassmembers class * implements xyz.omniecosystem.omnix.NativeEventCallback { *; }
-keepclassmembers class * implements xyz.omniecosystem.omnix.NativeAgentEventCallback { *; }
-keepclassmembers class * implements xyz.omniecosystem.omnix.NativeToolCallback { *; }
