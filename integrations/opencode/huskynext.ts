// Copy to ~/.config/opencode/plugins/huskynext.ts, or to .opencode/plugins/
// in a project. The huskynext binary must be on PATH; otherwise replace
// "huskynext" below with its absolute path.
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
          if (kind) execFile("huskynext", ["--notify", kind], () => {})
        }
      } catch {
        // The event stream ended or was aborted during unload.
      }
    })()
    return () => controller.abort()
  },
})
