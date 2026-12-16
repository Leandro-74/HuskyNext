// HuskyNext alert plugin for OpenCode.
// The Notifications page in HuskyNext installs and removes this file
// automatically. To install manually, copy it to
// ~/.config/opencode/plugins/huskynext.ts (or .opencode/plugins/ in a
// project) and ensure "huskynext" is on PATH, or replace it with the
// absolute path to the binary.
import { Plugin } from "@opencode/plugin"
import { execFile } from "node:child_process"

const ALERTS: Record<string, string> = {
  "session.execution.succeeded": "complete",
  "session.execution.failed": "error",
  "permission.asked": "attention",
  "form.created": "attention",
}

export default Plugin.define({
  id: "huskynext-notify",
  async setup(ctx) {
    const controller = new AbortController()
    void (async () => {
      try {
        for await (const event of ctx.event.subscribe({
          signal: controller.signal,
          types: [
            "session.execution.succeeded",
            "session.execution.failed",
            "permission.asked",
            "form.created",
          ],
        })) {
          const kind = ALERTS[event.type]
          if (kind)
            execFile("huskynext", ["--hook", "opencode", kind], () => {})
        }
      } catch {
        // The event stream ended or was aborted during unload.
      }
    })()
    return () => controller.abort()
  },
})
