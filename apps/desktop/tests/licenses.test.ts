import { describe, expect, it } from "vitest";

import { LICENSE_NOTICES, PROJECT_LICENSE } from "../src/licenses";

describe("license notices", () => {
  it("declares the project license", () => {
    expect(PROJECT_LICENSE).toBe("GPL-3.0-or-later");
    expect(LICENSE_NOTICES[0]).toMatchObject({
      component: "Sonovia",
      license: PROJECT_LICENSE,
    });
  });

  it("attributes both offline voices with their data licenses", () => {
    const byComponent = new Map(
      LICENSE_NOTICES.map((notice) => [notice.component, notice.license]),
    );
    expect(byComponent.get("es_MX-claude-high")).toBe("Apache-2.0");
    expect(byComponent.get("en_US-libritts_r-medium")).toBe("CC BY 4.0");
  });

  it("names the engine and the MP3 encoder", () => {
    const byComponent = new Map(
      LICENSE_NOTICES.map((notice) => [notice.component, notice.license]),
    );
    expect(byComponent.get("sherpa-onnx")).toBe("Apache-2.0");
    expect(byComponent.get("espeak-ng")).toBe("GPL-3.0-or-later");
    expect(byComponent.get("LAME (mp3lame-encoder)")).toBe("LGPL-3.0");
  });

  it("attributes the wave and the bundled fonts", () => {
    const byComponent = new Map(
      LICENSE_NOTICES.map((notice) => [notice.component, notice.license]),
    );
    expect(byComponent.get("siriwave")).toBe("MIT");
    expect(byComponent.get("Tipografías (@fontsource)")).toBe("OFL-1.1 / Apache-2.0");
  });

  it("keeps every notice documented", () => {
    for (const notice of LICENSE_NOTICES) {
      expect(notice.detail.length).toBeGreaterThan(20);
    }
  });
});
