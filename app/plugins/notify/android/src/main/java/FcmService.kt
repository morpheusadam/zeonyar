package app.wpyar.notify

import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.OutOfQuotaPolicy
import androidx.work.WorkManager
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage

/** Receives the data-only wake-up from the relay and runs one expedited poll; registers refreshed tokens. */
class FcmService : FirebaseMessagingService() {
    override fun onNewToken(token: String) {
        Push.ensureInit(this)
        Thread { try { Push.register(applicationContext, token) } catch (e: Exception) { } }.start()
    }

    override fun onMessageReceived(message: RemoteMessage) {
        val req = OneTimeWorkRequestBuilder<PollWorker>()
            .setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
            .build()
        WorkManager.getInstance(applicationContext)
            .enqueueUniqueWork("wpyar-push-poll", ExistingWorkPolicy.REPLACE, req)
    }
}
