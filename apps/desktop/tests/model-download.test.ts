import { describe, expect, it } from "vitest";

import {
  downloadDetail,
  downloadPercent,
  errorCode,
  formatBytes,
  isCancelledDownload,
  isMissingModelsError,
  phaseLabel,
  voiceLabel,
} from "../src/model-download";
import type { ModelProgress } from "../src/types";

const downloading: ModelProgress = {
  voice: "es_MX-claude-high",
  phase: "downloading",
  downloaded: 33_603_945,
  total: 67_207_890,
  overall_downloaded: 33_603_945,
  overall_total: 149_246_201,
};

describe("formatBytes", () => {
  it("rounds large sizes and keeps one decimal below 100 MB", () => {
    expect(formatBytes(67_207_890)).toBe("67,2 MB");
    expect(formatBytes(149_246_201)).toBe("149 MB");
  });

  it("never prints a negative or NaN size", () => {
    expect(formatBytes(0)).toBe("0 MB");
    expect(formatBytes(Number.NaN)).toBe("0 MB");
    expect(formatBytes(-4)).toBe("0 MB");
  });
});

describe("downloadPercent", () => {
  it("uses the whole run, not the current voice", () => {
    expect(downloadPercent(downloading)).toBe(22);
    expect(
      downloadPercent({ ...downloading, overall_downloaded: 149_246_201 }),
    ).toBe(100);
  });

  it("clamps out-of-range counters", () => {
    expect(downloadPercent({ ...downloading, overall_downloaded: 999_999_999 })).toBe(100);
    expect(downloadPercent({ ...downloading, overall_downloaded: -1 })).toBe(0);
    expect(downloadPercent({ ...downloading, overall_total: 0 })).toBe(0);
  });
});

describe("phaseLabel", () => {
  it("names every phase", () => {
    expect(phaseLabel("downloading")).toBe("Descargando");
    expect(phaseLabel("verifying")).toBe("Verificando integridad");
    expect(phaseLabel("extracting")).toBe("Descomprimiendo");
    expect(phaseLabel("installing")).toBe("Instalando");
    expect(phaseLabel("completed")).toBe("Instalada");
  });
});

describe("voiceLabel", () => {
  it("translates the two voices and keeps unknown names", () => {
    expect(voiceLabel("es_MX-claude-high")).toBe("Español");
    expect(voiceLabel("en_US-libritts_r-medium")).toBe("Inglés");
    expect(voiceLabel("otra-voz")).toBe("otra-voz");
  });
});

describe("downloadDetail", () => {
  it("shows the bytes of the current voice while downloading", () => {
    expect(downloadDetail(downloading)).toBe(
      "Español: Descargando · 33,6 MB de 67,2 MB (22 %)",
    );
  });

  it("only shows the phase once the archive is complete", () => {
    expect(downloadDetail({ ...downloading, phase: "verifying" })).toBe(
      "Español: Verificando integridad · 22 %",
    );
  });
});

describe("error codes", () => {
  it("reads the code from the IPC payload", () => {
    expect(errorCode({ code: "E_LOCAL_MODEL", message: "faltan" })).toBe("E_LOCAL_MODEL");
    expect(errorCode("texto")).toBeNull();
    expect(errorCode(null)).toBeNull();
  });

  it("recognizes the missing models and cancellation codes", () => {
    expect(isMissingModelsError({ code: "E_LOCAL_MODEL" })).toBe(true);
    expect(isMissingModelsError({ code: "E_CONFIG" })).toBe(false);
    expect(isCancelledDownload({ code: "E_MODEL_CANCELLED" })).toBe(true);
    expect(isCancelledDownload({ code: "E_MODEL_NETWORK" })).toBe(false);
  });
});
