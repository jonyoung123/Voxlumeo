import { describe, expect, it } from "vitest";
import { describeAvailability, formatDuration, formatTimestamp, identifyOutcomeSchema, pickBestTrack, type TrackCandidate } from "./providers";

describe("provider models", () => {
  it("formats durations and timestamps", () => {
    expect(formatDuration(125)).toBe("2:05");
    expect(formatDuration(null)).toBeNull();
    expect(formatDuration(0)).toBeNull();
    expect(formatTimestamp(62_500)).toBe("1:02.5");
  });

  it("describes availability honestly", () => {
    expect(describeAvailability({ instrumental: true, hasSynced: false, hasPlain: false })).toBe("Instrumental");
    expect(describeAvailability({ instrumental: false, hasSynced: true, hasPlain: true })).toBe("Timed lyrics");
    expect(describeAvailability({ instrumental: false, hasSynced: false, hasPlain: true })).toBe("Lyrics (not timed)");
    expect(describeAvailability({ instrumental: false, hasSynced: false, hasPlain: false })).toBe("No lyrics");
  });

  it("parses identify outcomes from native", () => {
    expect(identifyOutcomeSchema.parse({ outcome: "noMatch" }).outcome).toBe("noMatch");
    const m = identifyOutcomeSchema.parse({
      outcome: "match",
      title: "T",
      artist: "A",
      album: null,
      providerOffsetSec: 12.5,
      source: "s",
      librarySongId: null,
    });
    expect(m.outcome === "match" && m.title).toBe("T");
  });
});

describe("pickBestTrack", () => {
  const track = (id: number, trackName: string, artistName: string, extra: Partial<TrackCandidate> = {}): TrackCandidate => ({
    id,
    trackName,
    artistName,
    albumName: null,
    durationSec: null,
    instrumental: false,
    hasSynced: false,
    hasPlain: true,
    ...extra,
  });

  it("prefers the same title and artist, then timed lyrics", () => {
    const results = [
      track(1, "No Me Without You", "Someone Else"),
      track(2, "No Me Without You", "Dunsin Oyekan"),
      track(3, "No Me Without You (Live)", "Dunsin Oyekan", { hasSynced: true }),
    ];
    expect(pickBestTrack(results, "No Me Without You", "Dunsin Oyekan")?.id).toBe(3);
  });

  it("ignores featured artists and accents", () => {
    expect(pickBestTrack([track(4, "Jesús Reigns", "Choir")], "Jesus Reigns (feat. X)", "Choir ft. X")?.id).toBe(4);
  });

  it("returns null rather than guessing", () => {
    expect(pickBestTrack([track(5, "A Different Song", "Dunsin Oyekan")], "No Me Without You", "Dunsin Oyekan")).toBeNull();
    const instrumental = track(6, "No Me Without You", "Dunsin Oyekan", { instrumental: true, hasPlain: false });
    expect(pickBestTrack([instrumental, track(7, "No Me Without You", "Dunsin Oyekan")], "No Me Without You", "Dunsin Oyekan")?.id).toBe(7);
    expect(pickBestTrack([], "Anything", "")).toBeNull();
  });

  it("never picks a same-titled song by a different artist", () => {
    // Seen on LRCLIB: no John Olasupo entries, but many other "We Pray" songs.
    const others = [
      track(8, "WE PRAY", "Coldplay, Little Simz, Burna Boy, Elyanna, Martina Stoessel"),
      track(9, "We Pray", "Michael Bublé", { hasSynced: false }),
    ];
    expect(pickBestTrack(others, "We Pray", "John Olasupo")).toBeNull();
    // Without a known artist a clear title match is still fine.
    expect(pickBestTrack(others, "We Pray", "")?.id).toBe(8);
  });
});
