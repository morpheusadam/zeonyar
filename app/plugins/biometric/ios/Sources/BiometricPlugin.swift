import LocalAuthentication
import SwiftRs
import Tauri
import UIKit
import WebKit

class PromptArgs: Decodable {
    let title: String?
    let cancel: String?
}

/// Face ID / Touch ID check. The in-app PIN is the fallback, so no device-passcode fallback here.
class BiometricPlugin: Plugin {
    @objc public func status(_ invoke: Invoke) {
        let context = LAContext()
        var error: NSError?
        let ok = context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &error)
        invoke.resolve(["available": ok])
    }

    @objc public func authenticate(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(PromptArgs.self)
        let context = LAContext()
        context.localizedCancelTitle = args.cancel
        var error: NSError?
        guard context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &error) else {
            invoke.resolve(["ok": false])
            return
        }
        context.evaluatePolicy(
            .deviceOwnerAuthenticationWithBiometrics,
            localizedReason: args.title ?? "Unlock"
        ) { success, _ in
            invoke.resolve(["ok": success])
        }
    }
}

@_cdecl("init_plugin_wpyar_biometric")
func initPlugin() -> Plugin {
    return BiometricPlugin()
}
