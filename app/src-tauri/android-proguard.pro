# QR scanner (tauri-plugin-barcode-scanner = CameraX + ML Kit via Play services).
# R8 full mode renamed/merged ML Kit + gms internals and the scanner crashed at the first frame
# (NPE in Object.getClass() inside mlkit_vision_common). Keep these packages untouched.
-keep class app.tauri.** { *; }
-keep class app.wpyar.** { *; }
-keep class androidx.camera.** { *; }
-keep class com.google.mlkit.** { *; }
-keep class com.google.android.gms.internal.mlkit_vision_** { *; }
-keep class com.google.android.gms.internal.mlkit_common.** { *; }
-keep class com.google.android.gms.vision.** { *; }
-keep class com.google.firebase.components.** { *; }
-keep class com.google.common.util.concurrent.** { *; }
-keep class com.google.android.gms.tasks.** { *; }
-keep class com.google.android.gms.common.internal.** { *; }
-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod,Exceptions
-dontwarn com.google.mlkit.**
-dontwarn androidx.camera.**
