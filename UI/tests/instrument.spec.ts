import { expect, test } from "@playwright/test";
import { descriptors, installNativeBridge } from "./nativeBridge";

test("24 independent dials and Freeze round trip through host automation in physical units", async ({
  page,
}) => {
  await installNativeBridge(page);
  await page.goto("/");
  await expect(page.locator("[data-connection]")).toHaveText("Connected");
  await expect(page.getByRole("slider")).toHaveCount(24);
  for (const p of descriptors.filter((p) => p.id !== "gFreeze")) {
    const address = p.id.startsWith("g") ? p.name : "Sample " + p.name;
    const knob = page.getByRole("slider", { name: address, exact: true });
    await expect(knob).toHaveAttribute("data-parameter", p.id);
    await expect(knob).toHaveValue(String(p.initial));
    await knob.press("End");
    await expect
      .poll(() => page.evaluate(() => window.__testBridge.calls.slice(-3)))
      .toEqual([
        { name: "setGesture", params: [p.id, true] },
        { name: "setParameter", params: [p.id, p.maximum] },
        { name: "setGesture", params: [p.id, false] },
      ]);
    await page.evaluate(({ id, minimum }) => {
      const state = structuredClone(window.__testBridge.state);
      state.parameters[id] = minimum;
      window.__testBridge.emit(state);
    }, p);
    await expect(knob).toHaveValue(String(p.minimum));
  }
  const freeze = page.getByRole("switch", { name: "Freeze" });
  await expect(freeze).not.toBeChecked();
  await freeze.press("Space");
  await expect(freeze).toBeChecked();
  await expect
    .poll(() => page.evaluate(() => window.__testBridge.calls.slice(-3)))
    .toEqual([
      { name: "setGesture", params: ["gFreeze", true] },
      { name: "setParameter", params: ["gFreeze", 1] },
      { name: "setGesture", params: ["gFreeze", false] },
    ]);
  await page.evaluate(() => {
    window.__testBridge.state.parameters.gFreeze = 0;
    window.__testBridge.emit(window.__testBridge.state);
  });
  await expect(freeze).not.toBeChecked();
});
test("pointer gestures support fine movement, cancellation, external updates and default reset", async ({
  page,
}) => {
  await installNativeBridge(page);
  await page.goto("/");
  const knob = page.getByRole("slider", { name: "Sample A Position", exact: true });
  await expect(page.locator("[data-connection]")).toHaveText("Connected");
  await knob.press("Home");
  await knob.evaluate((el) =>
    el.addEventListener(
      "pointerdown",
      (e) => (el.dataset.pointer = String((e as PointerEvent).pointerId)),
    ),
  );
  const box = (await knob.boundingBox())!;
  const x = box.x + box.width / 2,
    y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 90, { steps: 5 });
  await expect(knob).toHaveValue("50");
  await page.keyboard.down("Shift");
  await page.mouse.move(x, y - 180, { steps: 4 });
  await page.keyboard.up("Shift");
  await expect(knob).toHaveValue("55");
  await page.evaluate(() => {
    const state = structuredClone(window.__testBridge.state);
    state.parameters.aPosition = 88;
    window.__testBridge.emit(state);
  });
  await expect(knob).toHaveValue("55");
  await knob.dispatchEvent("pointercancel", {
    pointerId: Number(await knob.getAttribute("data-pointer")),
  });
  await expect(page.locator("[data-dragging]")).toHaveCount(0);
  await page.mouse.up();
  await expect
    .poll(() => page.evaluate(() => window.__testBridge.calls.at(-1)))
    .toEqual({ name: "setGesture", params: ["aPosition", false] });
  await page.evaluate(() => window.__testBridge.emit(window.__testBridge.state));
  await expect(knob).toHaveValue("88");
  await knob.dblclick();
  await expect(knob).toHaveValue("35");
  await expect(knob).toHaveAttribute("aria-valuetext", "35%");
});
test("sample lifecycle uses the native chooser, revisioned waveform, cancellation and relink", async ({
  page,
}) => {
  await installNativeBridge(page);
  await page.goto("/");
  const a = page.getByRole("region", { name: "Sample A", exact: true });
  await a.getByRole("button", { name: "Load Sample A" }).click();
  await expect
    .poll(() => page.evaluate(() => window.__testBridge.calls.at(-1)))
    .toEqual({ name: "selectSample", params: [0] });
  await page.evaluate(() => {
    const s = window.__testBridge.state;
    s.samples[0] = { ...s.samples[0], name: "弦.mp3", status: "loading", progress: 0.45 };
    window.__testBridge.emit(s);
  });
  await expect(a.getByRole("status")).toHaveText("Loading 45%");
  await a.getByRole("button", { name: "Cancel loading Sample A" }).click();
  await expect
    .poll(() => page.evaluate(() => window.__testBridge.calls.at(-1)))
    .toEqual({ name: "cancelSample", params: [0] });
  await page.evaluate(() => {
    const s = window.__testBridge.state;
    window.__testBridge.peaks[0] = [0, 0.25, 1, 0.75];
    s.samples[0] = {
      ...s.samples[0],
      status: "ready",
      revision: 2,
      frames: 12000,
      sampleRate: 48000,
      channels: 2,
    };
    window.__testBridge.emit(s);
  });
  const wave = a.getByRole("img", { name: "Sample A waveform" });
  await expect(wave.locator("path")).toHaveAttribute(
    "d",
    "M 0 1 L 1 0.75 L 2 0 L 3 0.25 L 3 1.75 L 2 2 L 1 1.25 L 0 1 Z",
  );
  await expect(a.getByRole("button", { name: "Replace Sample A" })).toContainText("弦.mp3");
  await a.getByRole("slider", { name: "Sample A Position", exact: true }).press("End");
  await expect(a.locator(".play-position")).toHaveAttribute("style", "left: 100%;");
  await page.evaluate(() => {
    window.__testBridge.state.readCenters = [0.375, -1];
    window.__testBridge.emit(window.__testBridge.state);
  });
  await expect(a.locator(".play-position")).toHaveAttribute("style", "left: 37.5%;");
  const level = a.getByRole("slider", { name: "Sample A Level" });
  await level.press("End");
  await expect(level).toHaveAttribute("aria-valuetext", "8.0 dB");
  await level.press("Home");
  await expect(level).toHaveAttribute("aria-valuetext", "−∞ dB");
  await level.dblclick();
  await expect(level).toHaveAttribute("aria-valuetext", "0.0 dB");
  await page.evaluate(() => {
    for (let i = 0; i < 5; i++) window.__testBridge.emit(window.__testBridge.state);
  });
  await expect
    .poll(() =>
      page.evaluate(() => window.__testBridge.calls.filter((c) => c.name === "getWaveform")),
    )
    .toEqual([{ name: "getWaveform", params: [0, 2] }]);
  await a.getByRole("button", { name: "Clear Sample A" }).click();
  await expect
    .poll(() => page.evaluate(() => window.__testBridge.calls.at(-1)))
    .toEqual({ name: "clearSample", params: [0] });
  await page.evaluate(() => {
    const s = window.__testBridge.state;
    s.samples[0] = { ...s.samples[0], revision: 3, status: "missing", frames: 0 };
    window.__testBridge.emit(s);
  });
  await expect(a.getByRole("status")).toHaveText("File missing");
  await expect(wave).toHaveCount(0);
  await a.getByRole("button", { name: "Locate Sample A" }).click();
  await expect
    .poll(() => page.evaluate(() => window.__testBridge.calls.at(-1)))
    .toEqual({ name: "selectSample", params: [0] });
  await page.evaluate(() => {
    const s = window.__testBridge.state;
    s.samples[1] = { ...s.samples[1], status: "error", error: "Unsupported encoding" };
    window.__testBridge.emit(s);
  });
  await expect(
    page.getByRole("region", { name: "Sample B", exact: true }).getByRole("status"),
  ).toHaveText("Unsupported encoding");
  await page.evaluate(() => {
    window.__testBridge.raw({ samples: [], parameters: {} });
  });
  await expect(a.getByRole("status")).toHaveText("File missing");
});
test("dial surface follows scaled input and only exposes value when interacting", async ({
  page,
}) => {
  await page.goto("/");
  const knob = page.getByRole("slider", { name: "Attack", exact: true });
  const control = knob.locator("../..");
  await expect(control.locator("output")).toHaveCSS("opacity", "0");
  await knob.press("Home");
  await expect(control.locator("output")).toHaveCSS("opacity", "1");
  const min = await knob
    .locator("..")
    .locator("div")
    .evaluate((el) => getComputedStyle(el).transform);
  await knob.press("End");
  const max = await knob
    .locator("..")
    .locator("div")
    .evaluate((el) => getComputedStyle(el).transform);
  expect(min).not.toBe(max);
  await knob.dblclick();
  await expect(knob).toHaveValue("70");
  await expect(page.getByRole("img", { name: /waveform/ })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Load Sample A" })).toBeDisabled();
});
for (const size of [
  { width: 800, height: 500 },
  { width: 1100, height: 688 },
  { width: 1586, height: 992 },
  { width: 390, height: 844 },
]) {
  test(`self-contained, reachable interface at ${size.width} × ${size.height}`, async ({
    page,
  }, info) => {
    const requests: string[] = [];
    const errors: string[] = [];
    page.on("request", (r) => requests.push(r.url()));
    page.on("pageerror", (e) => errors.push(e.message));
    await page.setViewportSize(size);
    await page.goto("/");
    await page.evaluate(() => document.fonts.ready);
    await expect(page.getByRole("img", { name: "Electro-Bow", exact: true })).toBeVisible();
    await expect(page.getByRole("img", { name: "by Unholy People" })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
    if (size.width > 640)
      expect(
        await page.evaluate(() => document.documentElement.scrollHeight <= innerHeight + 1),
      ).toBe(true);
    for (const input of await page.getByRole("slider").all()) {
      const box = (await input.boundingBox())!;
      expect(box.width).toBeGreaterThanOrEqual(44);
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(size.width);
    }
    await page.screenshot({ path: info.outputPath("instrument.png"), fullPage: true });
    expect(
      requests.filter(
        (url) => !url.startsWith("http://127.0.0.1:4173/") && !url.startsWith("data:"),
      ),
    ).toEqual([]);
    const resources = requests
      .filter((u) => u.includes("127.0.0.1:4173"))
      .map((u) => new URL(u).pathname);
    expect(
      resources.every((path) => ["/", "/app.css", "/app.js", "/favicon.ico"].includes(path)),
    ).toBe(true);
    expect(errors).toEqual([]);
  });
}

test("keyboard rings and pointer readouts follow the input modality across knob sizes", async ({
  page,
}, info) => {
  await installNativeBridge(page);
  await page.goto("/");
  await expect(page.locator("[data-connection]")).toHaveText("Connected");
  await page.keyboard.press("Tab");
  await expect(page.locator("#gAttack")).toBeFocused();
  await expect(page.locator("#gAttack").locator("..")).toHaveCSS("outline-style", "solid");
  for (const id of ["gAttack", "gSensitivity", "aDensity"]) {
    const input = page.locator("#" + id);
    const dial = input.locator("..");
    const box = (await input.boundingBox())!;
    const x = box.x + box.width / 2;
    const y = box.y + box.height / 2;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await expect(input).toBeFocused();
    await expect(dial).toHaveCSS("outline-style", "none");
    await page.screenshot({ path: info.outputPath(id + "-down.png") });
    await page.keyboard.down("Shift");
    await page.mouse.move(x, y - 16, { steps: 4 });
    await expect(dial).toHaveCSS("outline-style", "none");
    await expect(input.locator("../..").locator("output")).toHaveCSS("opacity", "1");
    await page.screenshot({ path: info.outputPath(id + "-drag.png") });
    await page.keyboard.up("Shift");
    await page.mouse.up();
    await expect(dial).toHaveCSS("outline-style", "none");
    await input.press("ArrowRight");
    await expect(dial).toHaveCSS("outline-style", "solid");
  }
});

test("losing pointer capture ends the active automation gesture once", async ({ page }) => {
  await installNativeBridge(page);
  await page.goto("/");
  await expect(page.locator("[data-connection]")).toHaveText("Connected");
  const input = page.locator("#gSensitivity");
  await input.evaluate((el) =>
    el.addEventListener(
      "gotpointercapture",
      (event) => el.releasePointerCapture((event as PointerEvent).pointerId),
      { once: true },
    ),
  );
  await input.hover();
  await page.mouse.down();
  const box = (await input.boundingBox())!;
  await page.mouse.move(box.x, box.y, { steps: 3 });
  await expect(page.locator("[data-dragging]")).toHaveCount(0);
  await page.mouse.up();
  expect(
    await page.evaluate(() => window.__testBridge.calls.filter((c) => c.name === "setGesture")),
  ).toEqual([
    { name: "setGesture", params: ["gSensitivity", true] },
    { name: "setGesture", params: ["gSensitivity", false] },
  ]);
});

test("restored controls first appear with valid host state and an older reply cannot overwrite an event", async ({
  page,
}) => {
  await installNativeBridge(page, true);
  await page.goto("/");
  await page.waitForFunction(() => !!window.__testBridge.releaseInitial);
  await expect(page.getByRole("slider")).toHaveCount(0);
  await page.evaluate(() => {
    const state = structuredClone(window.__testBridge.state);
    state.parameters.gSensitivity = 73;
    state.parameters.gFreeze = 1;
    window.__testBridge.raw(state);
    window.__testBridge.releaseInitial!();
  });
  await expect(page.locator("#gSensitivity")).toHaveValue("73");
  await expect(page.getByRole("switch")).toBeChecked();
});

test("the compact parameter acknowledgement preserves every drag update and gesture boundary", async ({
  page,
}) => {
  await installNativeBridge(page);
  await page.goto("/");
  await expect(page.locator("[data-connection]")).toHaveText("Connected");
  await page.evaluate(() =>
    window.__JUCE__!.initialisationData.__juce__functions.push("setParameterValue"),
  );
  const input = page.locator("#gSensitivity");
  await input.hover();
  const box = (await input.boundingBox())!;
  await page.mouse.down();
  for (const delta of [9, 18, 27]) {
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2 - delta);
    await expect(input).toHaveValue(String(55 + delta / 1.8));
  }
  await page.mouse.up();
  expect(
    await page.evaluate(() => window.__testBridge.calls.filter((c) => c.name !== "getPluginState")),
  ).toEqual([
    { name: "setGesture", params: ["gSensitivity", true] },
    ...[60, 65, 70].map((value) => ({
      name: "setParameterValue",
      params: ["gSensitivity", value],
    })),
    { name: "setGesture", params: ["gSensitivity", false] },
  ]);
});
