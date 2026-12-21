package app.wpyar.notify

import android.content.Context
import androidx.work.Worker
import androidx.work.WorkerParameters

/** WorkManager entry point: one background pass; retry (with backoff) only a few times. */
class PollWorker(ctx: Context, params: WorkerParameters) : Worker(ctx, params) {
    override fun doWork(): Result {
        return try {
            when (Poller.run(applicationContext, false)) {
                PollResult.DONE -> Result.success()
                PollResult.RETRY -> if (runAttemptCount < 3) Result.retry() else Result.success()
            }
        } catch (e: Exception) {
            if (runAttemptCount < 3) Result.retry() else Result.success()
        }
    }
}
