import { describe, expect, it } from "vitest";
import { listAudioDevices, nativeCapabilities, readClipboardText, readSelectedText } from "../src/lib/native";

describe("browser native capabilities", () => {
  it("reports native integration unavailable without Tauri", async () => {
    const capabilities = await nativeCapabilities();
    expect(capabilities).toMatchObject({
      audioPlayback: false,
      outputDeviceSelection: false,
      clipboardRead: false,
      selectionCapture: false,
      globalShortcuts: false,
      autostart: false,
      tray: false,
      singleInstance: false
    });
    expect(await listAudioDevices()).toEqual([]);
    await expect(readClipboardText()).rejects.toThrow("unavailable in the browser");
    await expect(readSelectedText()).rejects.toThrow("unavailable in the browser");
  });
});
