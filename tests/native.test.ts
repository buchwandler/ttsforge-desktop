import { describe, expect, it } from "vitest";
import { installNativeSpacy, listAudioDevices, nativeCapabilities, readClipboardText, readSelectedText, managedPackageStatus, updateManagedPackage, repairManagedPackage, updateManagedPackages, mimoCredentialStatus, saveMimoCredentials, clearMimoCredentials } from "../src/lib/native";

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
    await expect(installNativeSpacy({ language: "en-US", tier: "sm", offline: false })).rejects.toThrow("unavailable in the browser");
    await expect(readClipboardText()).rejects.toThrow("unavailable in the browser");
    await expect(managedPackageStatus()).rejects.toThrow("unavailable in the browser");
    await expect(updateManagedPackage("readio")).rejects.toThrow("unavailable in the browser");
    await expect(repairManagedPackage("readio")).rejects.toThrow("unavailable in the browser");
    await expect(updateManagedPackages()).rejects.toThrow("unavailable in the browser");
    await expect(mimoCredentialStatus()).rejects.toThrow("only available in the desktop app");
    await expect(saveMimoCredentials({ credentialKind: "pay_as_you_go", apiKey: "sk-browser-test", baseUrl: null })).rejects.toThrow("only available in the desktop app");
    await expect(clearMimoCredentials()).rejects.toThrow("only available in the desktop app");
    await expect(readSelectedText()).rejects.toThrow("unavailable in the browser");
  });
});
