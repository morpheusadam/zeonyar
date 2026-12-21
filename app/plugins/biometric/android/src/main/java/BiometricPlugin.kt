package app.wpyar.biometric

import android.app.Activity
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class PromptArgs {
    var title: String = ""
    var cancel: String = ""
}

/** Fingerprint / face check. Only strong biometrics count; the in-app PIN is the fallback. */
@TauriPlugin
class BiometricPlugin(private val activity: Activity) : Plugin(activity) {
    private val strong = BiometricManager.Authenticators.BIOMETRIC_STRONG

    @Command
    fun status(invoke: Invoke) {
        val ok = BiometricManager.from(activity).canAuthenticate(strong) ==
            BiometricManager.BIOMETRIC_SUCCESS
        invoke.resolve(JSObject().put("available", ok))
    }

    @Command
    fun authenticate(invoke: Invoke) {
        val args = invoke.parseArgs(PromptArgs::class.java)
        val host = activity as? FragmentActivity
        if (host == null) {
            invoke.reject("unavailable")
            return
        }
        host.runOnUiThread {
            try {
                val callback = object : BiometricPrompt.AuthenticationCallback() {
                    override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                        invoke.resolve(JSObject().put("ok", true))
                    }

                    override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                        invoke.resolve(JSObject().put("ok", false))
                    }
                }
                val prompt = BiometricPrompt(host, ContextCompat.getMainExecutor(host), callback)
                val info = BiometricPrompt.PromptInfo.Builder()
                    .setTitle(args.title)
                    .setNegativeButtonText(args.cancel)
                    .setAllowedAuthenticators(strong)
                    .build()
                prompt.authenticate(info)
            } catch (e: Exception) {
                invoke.reject("failed")
            }
        }
    }
}
