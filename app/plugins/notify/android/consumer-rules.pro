-keep class app.wpyar.notify.PollWorker { *; }
-keep class app.wpyar.notify.NotifyPlugin { *; }
# WorkManager uses Room: R8 must keep the generated database impl (crash: Failed to create WorkDatabase)
-keep class * extends androidx.room.RoomDatabase { <init>(); }
-keep class androidx.work.impl.WorkDatabase_Impl { *; }
-keep class * extends androidx.work.ListenableWorker { <init>(android.content.Context, androidx.work.WorkerParameters); }
