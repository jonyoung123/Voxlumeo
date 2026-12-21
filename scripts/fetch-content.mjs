#!/usr/bin/env node
// Downloads and converts the bundled public-domain content into
// `public/data/`. Developer tool only: the app never downloads content.
//
//   node scripts/fetch-content.mjs            # Bibles + books
//   node scripts/fetch-content.mjs bibles     # one group
//   node scripts/fetch-content.mjs bibles=bsb,bbe   # only these editions
//
// Every source is recorded with its URL, retrieval date and SHA-256 in the
// generated manifests so that the rights audit (AGENTS.md §14) can trace
// each file. Re-running is deterministic for unchanged sources.
// Hymn texts are authored data (public/data/hymns/hymns.json); this script
// only validates them.

import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const ROOT = resolve(import.meta.dirname, "..");
const DATA = join(ROOT, "public", "data");
const today = new Date().toISOString().slice(0, 10);

/** USFM code, eBible VPL code, English name, testament, extra aliases. */
const BOOKS = [
  ["GEN", "GEN", "Genesis", "ot", ["gen", "ge", "gn"]],
  ["EXO", "EXO", "Exodus", "ot", ["exod", "exo", "exd"]],
  ["LEV", "LEV", "Leviticus", "ot", ["lev", "lv"]],
  ["NUM", "NUM", "Numbers", "ot", ["num", "nm", "nb"]],
  ["DEU", "DEU", "Deuteronomy", "ot", ["deut", "deu", "dt"]],
  ["JOS", "JOS", "Joshua", "ot", ["josh", "jos", "jsh"]],
  ["JDG", "JDG", "Judges", "ot", ["judg", "jdg", "jdgs"]],
  ["RUT", "RUT", "Ruth", "ot", ["rth"]],
  ["1SA", "1SA", "1 Samuel", "ot", ["1 sam", "1 sa", "1 sm"]],
  ["2SA", "2SA", "2 Samuel", "ot", ["2 sam", "2 sa", "2 sm"]],
  ["1KI", "1KI", "1 Kings", "ot", ["1 kgs", "1 ki", "1 kin"]],
  ["2KI", "2KI", "2 Kings", "ot", ["2 kgs", "2 ki", "2 kin"]],
  ["1CH", "1CH", "1 Chronicles", "ot", ["1 chron", "1 chr", "1 ch"]],
  ["2CH", "2CH", "2 Chronicles", "ot", ["2 chron", "2 chr", "2 ch"]],
  ["EZR", "EZR", "Ezra", "ot", ["ezr"]],
  ["NEH", "NEH", "Nehemiah", "ot", ["neh"]],
  ["EST", "EST", "Esther", "ot", ["esth", "est"]],
  ["JOB", "JOB", "Job", "ot", ["jb"]],
  ["PSA", "PSA", "Psalms", "ot", ["psalm", "ps", "psa", "pss", "psm"]],
  ["PRO", "PRO", "Proverbs", "ot", ["prov", "pro", "prv"]],
  ["ECC", "ECC", "Ecclesiastes", "ot", ["eccl", "ecc", "eccles", "qoheleth"]],
  ["SNG", "SOL", "Song of Solomon", "ot", ["song of songs", "song", "songs", "sos", "canticles", "song of sol"]],
  ["ISA", "ISA", "Isaiah", "ot", ["isa"]],
  ["JER", "JER", "Jeremiah", "ot", ["jer", "jr"]],
  ["LAM", "LAM", "Lamentations", "ot", ["lam"]],
  ["EZK", "EZE", "Ezekiel", "ot", ["ezek", "eze", "ezk"]],
  ["DAN", "DAN", "Daniel", "ot", ["dan", "dn"]],
  ["HOS", "HOS", "Hosea", "ot", ["hos"]],
  ["JOL", "JOE", "Joel", "ot", ["jl"]],
  ["AMO", "AMO", "Amos", "ot", ["amo"]],
  ["OBA", "OBA", "Obadiah", "ot", ["obad", "oba"]],
  ["JON", "JON", "Jonah", "ot", ["jnh"]],
  ["MIC", "MIC", "Micah", "ot", ["mic"]],
  ["NAM", "NAH", "Nahum", "ot", ["nah"]],
  ["HAB", "HAB", "Habakkuk", "ot", ["hab"]],
  ["ZEP", "ZEP", "Zephaniah", "ot", ["zeph", "zep"]],
  ["HAG", "HAG", "Haggai", "ot", ["hag"]],
  ["ZEC", "ZEC", "Zechariah", "ot", ["zech", "zec"]],
  ["MAL", "MAL", "Malachi", "ot", ["mal"]],
  ["MAT", "MAT", "Matthew", "nt", ["matt", "mat", "mt"]],
  ["MRK", "MAR", "Mark", "nt", ["mrk", "mk"]],
  ["LUK", "LUK", "Luke", "nt", ["luk", "lk"]],
  ["JHN", "JOH", "John", "nt", ["jhn", "jn"]],
  ["ACT", "ACT", "Acts", "nt", ["act", "acts of the apostles"]],
  ["ROM", "ROM", "Romans", "nt", ["rom", "rm"]],
  ["1CO", "1CO", "1 Corinthians", "nt", ["1 cor", "1 co"]],
  ["2CO", "2CO", "2 Corinthians", "nt", ["2 cor", "2 co"]],
  ["GAL", "GAL", "Galatians", "nt", ["gal"]],
  ["EPH", "EPH", "Ephesians", "nt", ["eph", "ephes"]],
  ["PHP", "PHI", "Philippians", "nt", ["phil", "php"]],
  ["COL", "COL", "Colossians", "nt", ["col"]],
  ["1TH", "1TH", "1 Thessalonians", "nt", ["1 thess", "1 thes", "1 th"]],
  ["2TH", "2TH", "2 Thessalonians", "nt", ["2 thess", "2 thes", "2 th"]],
  ["1TI", "1TI", "1 Timothy", "nt", ["1 tim", "1 ti"]],
  ["2TI", "2TI", "2 Timothy", "nt", ["2 tim", "2 ti"]],
  ["TIT", "TIT", "Titus", "nt", ["tit"]],
  ["PHM", "PHM", "Philemon", "nt", ["philem", "phm"]],
  ["HEB", "HEB", "Hebrews", "nt", ["heb"]],
  ["JAS", "JAM", "James", "nt", ["jas", "jm"]],
  ["1PE", "1PE", "1 Peter", "nt", ["1 pet", "1 pe", "1 pt"]],
  ["2PE", "2PE", "2 Peter", "nt", ["2 pet", "2 pe", "2 pt"]],
  ["1JN", "1JO", "1 John", "nt", ["1 jn", "1 jhn", "1 jo"]],
  ["2JN", "2JO", "2 John", "nt", ["2 jn", "2 jhn", "2 jo"]],
  ["3JN", "3JO", "3 John", "nt", ["3 jn", "3 jhn", "3 jo"]],
  ["JUD", "JUD", "Jude", "nt", ["jud", "jd"]],
  ["REV", "REV", "Revelation", "nt", ["rev", "revelations", "the revelation"]],
];

const EDITIONS = [
  {
    id: "web",
    file: "eng-web",
    name: "World English Bible",
    abbreviation: "WEB",
    year: 2020,
    license: "Public Domain",
    rightsNotice:
      "The World English Bible is in the public domain. “World English Bible” is a trademark of eBible.org: the text is bundled unmodified apart from removing formatting.",
  },
  {
    id: "kjv",
    file: "eng-kjv",
    name: "King James Version",
    abbreviation: "KJV",
    year: 1769,
    license: "Public Domain (outside the United Kingdom)",
    rightsNotice:
      "Public domain outside the United Kingdom. In the UK the Authorized Version is under Crown letters patent; printing or importing printed copies there needs permission. Square brackets marking supplied words were removed.",
  },
  {
    id: "asv",
    file: "eng-asv",
    name: "American Standard Version",
    abbreviation: "ASV",
    year: 1901,
    license: "Public Domain",
    rightsNotice: "The American Standard Version (1901) is in the public domain. Square brackets marking supplied words were removed.",
  },
  {
    id: "bsb",
    file: "engbsb",
    name: "Berean Standard Bible",
    abbreviation: "BSB",
    year: 2022,
    license: "Public Domain",
    rightsNotice:
      "The Berean Standard Bible was dedicated to the public domain by its publisher (BSB Publishing) in 2023; eBible.org lists it as public domain. Bundled unmodified apart from removing formatting.",
  },
  {
    id: "bbe",
    file: "engBBE",
    name: "Bible in Basic English",
    abbreviation: "BBE",
    year: 1965,
    license: "Public Domain (United States)",
    rightsNotice:
      "Public domain in the United States: Cambridge University Press published it without a copyright notice. The translator, S. H. Hooke, died in 1968, so it may still be in copyright in life + 70 year territories (such as the UK and EU) until 2038; check before public display there. Editorial asterisk markers were removed.",
  },
  {
    id: "darby",
    file: "engDBY",
    name: "Darby Translation",
    abbreviation: "DBY",
    year: 1890,
    license: "Public Domain",
    rightsNotice:
      "J. N. Darby's translation (1890) is in the public domain. Square brackets marking supplied words and asterisks marking word notes were removed.",
  },
  {
    id: "ylt",
    file: "engylt",
    name: "Young's Literal Translation",
    abbreviation: "YLT",
    year: 1898,
    license: "Public Domain",
    rightsNotice:
      "Robert Young's Literal Translation (1898 revision) is in the public domain. Square brackets marking supplied words were removed.",
  },
  {
    id: "webster",
    file: "engwebster",
    name: "Noah Webster Bible",
    abbreviation: "WBS",
    year: 1833,
    license: "Public Domain",
    rightsNotice:
      "Noah Webster's 1833 revision of the King James Version is in the public domain. Square brackets marking supplied words were removed.",
  },
];

const GUTENBERG_BOOKS = [
  {
    id: "orthodoxy",
    gutenberg: 130,
    title: "Orthodoxy",
    author: "G. K. Chesterton",
    year: 1908,
    rights:
      "Public domain in the United States (published 1908) and in countries with a life + 70 year term (author died 1936). Check other territories before public display.",
    // Chapter headings look like "IV THE ETHICS OF ELFLAND" on their own line.
    chapterPattern: /^(PREFACE|[IVX]+ [A-Z][A-Z ,'-]+)$/,
    skipUntil: /^PREFACE$/,
    titleCase: true,
  },
  {
    id: "imitation-of-christ",
    gutenberg: 1653,
    title: "The Imitation of Christ",
    author: "Thomas à Kempis",
    translator: "William Benham",
    year: 1874,
    rights:
      "Fifteenth-century text in a nineteenth-century translation (William Benham, died 1910). Public domain in the United States and in life + 70 year territories.",
    // "THE FIRST BOOK" starts a part; "CHAPTER I" lines start chapters, with the title on a following line.
    partPattern: /^THE (FIRST|SECOND|THIRD|FOURTH) BOOK$/,
    chapterPattern: /^CHAPTER [IVXL]+$/,
    skipUntil: /^THE FIRST BOOK$/,
    stripFootnotes: true,
  },
];

function sha256(buffer) {
  return createHash("sha256").update(buffer).digest("hex");
}

async function download(url) {
  const response = await fetch(url, { headers: { "User-Agent": "voxlumeo-content-script" } });
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  return Buffer.from(await response.arrayBuffer());
}

function writeJson(path, value) {
  writeFileSync(path, `${JSON.stringify(value)}\n`);
}

function cleanVerse(text) {
  return text
    .replace(/[¶]/g, "")
    .replace(/[[\]]/g, "")
    .replace(/\*+/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

/**
 * `only` limits the run to some edition ids (`bibles=bsb,bbe`); the other
 * editions keep their existing files and manifest entries untouched, so a
 * new edition never silently changes text that is already bundled.
 */
async function fetchBibles(only) {
  const dir = join(DATA, "bibles");
  mkdirSync(dir, { recursive: true });
  const byVpl = new Map(BOOKS.map(([code, vpl]) => [vpl, code]));
  const fetched = new Map();
  const chapterCounts = new Map();
  if (only) {
    for (const id of only) {
      if (!EDITIONS.some((e) => e.id === id)) throw new Error(`unknown edition ${id}`);
    }
    for (const book of JSON.parse(readFileSync(join(dir, "books.json"), "utf8")).books) {
      chapterCounts.set(book.code, book.chapters);
    }
  }
  const previous = only ? JSON.parse(readFileSync(join(dir, "editions.json"), "utf8")).editions : [];

  for (const edition of EDITIONS) {
    if (only && !only.includes(edition.id)) continue;
    const url = `https://ebible.org/Scriptures/${edition.file}_vpl.zip`;
    const zip = await download(url);
    const tmp = mkdtempSync(join(tmpdir(), "vx-bible-"));
    const zipPath = join(tmp, "src.zip");
    writeFileSync(zipPath, zip);
    const text = execFileSync("unzip", ["-p", zipPath, `${edition.file}_vpl.txt`], {
      maxBuffer: 64 * 1024 * 1024,
    }).toString("utf8");
    rmSync(tmp, { recursive: true, force: true });

    const books = new Map();
    let verseCount = 0;
    for (const line of text.split(/\r?\n/)) {
      const match = /^(\w{3}) (\d+):(\d+) (.*)$/.exec(line);
      if (!match) continue;
      const code = byVpl.get(match[1]);
      if (!code) continue; // Deuterocanonical books are not bundled yet.
      const chapter = Number(match[2]);
      const verse = Number(match[3]);
      const verseText = cleanVerse(match[4]);
      if (!verseText || chapter < 1 || verse < 1) continue;
      const chapters = books.get(code) ?? [];
      while (chapters.length < chapter) chapters.push([]);
      const verses = chapters[chapter - 1];
      while (verses.length < verse) verses.push("");
      verses[verse - 1] = verseText;
      books.set(code, chapters);
      verseCount += 1;
    }

    const editionDir = join(dir, edition.id);
    rmSync(editionDir, { recursive: true, force: true });
    mkdirSync(editionDir, { recursive: true });
    for (const [code] of BOOKS) {
      const chapters = books.get(code);
      if (!chapters) throw new Error(`${edition.id} is missing ${code}`);
      writeJson(join(editionDir, `${code}.json`), { c: chapters });
      chapterCounts.set(code, Math.max(chapterCounts.get(code) ?? 0, chapters.length));
    }

    fetched.set(edition.id, {
      id: edition.id,
      name: edition.name,
      abbreviation: edition.abbreviation,
      language: "en",
      year: edition.year,
      license: edition.license,
      rightsNotice: edition.rightsNotice,
      source: "eBible.org (verse-per-line edition)",
      sourceUrl: url,
      sourceSha256: sha256(zip),
      retrieved: today,
      canon: "protestant-66",
      verseCount,
    });
    console.log(`bible ${edition.id}: ${verseCount} verses`);
  }

  const manifest = EDITIONS.map((e) => fetched.get(e.id) ?? previous.find((p) => p.id === e.id)).filter(Boolean);
  writeJson(join(dir, "editions.json"), { version: 1, editions: manifest });
  writeJson(join(dir, "books.json"), {
    version: 1,
    books: BOOKS.map(([code, , name, testament, aliases]) => ({
      code,
      name,
      testament,
      chapters: chapterCounts.get(code),
      aliases: [...new Set([name.toLowerCase(), ...aliases])],
    })),
  });
}

const SMALL_WORDS = new Set(["of", "the", "in", "and", "a", "an", "to", "for", "on"]);

/** "IV THE ETHICS OF ELFLAND" → "IV. The Ethics of Elfland"; "CHAPTER II" → "Chapter II". */
function titleCase(text) {
  const words = text.trim().split(/\s+/);
  let numeral = null;
  if (/^[IVXL]+$/.test(words[0]) && words.length > 1) numeral = words.shift();
  let first = true;
  const cased = words.map((word, index) => {
    const lower = word.toLowerCase();
    const previous = words[index - 1]?.toLowerCase();
    if (previous === "chapter" && /^[ivxl]+$/.test(lower)) return word.toUpperCase();
    const out = !first && SMALL_WORDS.has(lower) ? lower : lower.charAt(0).toUpperCase() + lower.slice(1);
    first = false;
    return out;
  });
  return `${numeral ? `${numeral}. ` : ""}${cased.join(" ")}`;
}

function toParagraphs(lines, { stripFootnotes }) {
  const paragraphs = [];
  let current = [];
  const flush = () => {
    if (current.length) {
      let text = current.join(" ").replace(/\s+/g, " ").trim();
      if (stripFootnotes) text = text.replace(/\(\d+\)/g, "").replace(/_/g, "").replace(/\s+([,.;:])/g, "$1");
      if (text) paragraphs.push(text);
    }
    current = [];
  };
  for (const raw of lines) {
    const line = raw.trim();
    if (!line) {
      flush();
      continue;
    }
    if (stripFootnotes && /^\(\d+\) /.test(line)) {
      flush();
      continue;
    }
    current.push(line);
  }
  flush();
  return paragraphs;
}

async function fetchBooks() {
  const dir = join(DATA, "books");
  mkdirSync(dir, { recursive: true });
  const manifest = [];

  for (const book of GUTENBERG_BOOKS) {
    const url = `https://www.gutenberg.org/cache/epub/${book.gutenberg}/pg${book.gutenberg}.txt`;
    const raw = await download(url);
    const text = raw.toString("utf8").replace(/^﻿/, "");
    const start = text.indexOf("\n", text.search(/^\*\*\* START OF THE PROJECT GUTENBERG EBOOK/m));
    const end = text.search(/^\*\*\* END OF THE PROJECT GUTENBERG EBOOK/m);
    if (start < 0 || end < 0) throw new Error(`${book.id}: Gutenberg markers not found`);
    const lines = text.slice(start, end).split(/\r?\n/);

    const chapters = [];
    let part = null;
    let started = false;
    let current = null;
    let awaitingTitle = false;
    for (let i = 0; i < lines.length; i += 1) {
      const line = lines[i].trim();
      if (!started) {
        if (book.skipUntil.test(line)) started = true;
        else continue;
      }
      if (book.partPattern?.test(line)) {
        part = titleCase(line);
        continue;
      }
      if (book.chapterPattern.test(line)) {
        current = { heading: line, lines: [] };
        chapters.push(current);
        awaitingTitle = Boolean(book.partPattern);
        continue;
      }
      if (!current) continue;
      if (awaitingTitle) {
        if (!line) continue;
        // Title may wrap onto several lines until a blank line.
        const titleLines = [line];
        while (lines[i + 1]?.trim()) titleLines.push(lines[++i].trim());
        current.heading = `${part ? `${part} · ` : ""}${titleCase(current.heading)}: ${titleLines.join(" ")}`;
        awaitingTitle = false;
        continue;
      }
      current.lines.push(lines[i]);
    }

    const out = chapters
      .map((chapter) => ({
        title: book.titleCase ? titleCase(chapter.heading) : chapter.heading,
        paragraphs: toParagraphs(chapter.lines, book),
      }))
      .filter((chapter) => chapter.paragraphs.length > 0);

    const paragraphCount = out.reduce((sum, chapter) => sum + chapter.paragraphs.length, 0);
    const meta = {
      id: book.id,
      title: book.title,
      author: book.author,
      ...(book.translator ? { translator: book.translator } : {}),
      language: "en",
      year: book.year,
      edition: `Project Gutenberg eBook #${book.gutenberg} (plain text, header and licence removed)`,
      rights: book.rights,
      sourceUrl: url,
      sourceSha256: sha256(raw),
      retrieved: today,
      chapterCount: out.length,
      paragraphCount,
    };
    writeJson(join(dir, `${book.id}.json`), { ...meta, chapters: out });
    manifest.push(meta);
    console.log(`book ${book.id}: ${out.length} chapters, ${paragraphCount} paragraphs`);
  }
  writeJson(join(dir, "manifest.json"), { version: 1, books: manifest });
}

function validateHymns() {
  const path = join(DATA, "hymns", "hymns.json");
  const data = JSON.parse(readFileSync(path, "utf8"));
  const ids = new Set();
  for (const song of data.songs) {
    if (ids.has(song.id)) throw new Error(`duplicate hymn id ${song.id}`);
    ids.add(song.id);
    const sectionIds = new Set(song.sections.map((s) => s.id));
    for (const id of song.order ?? []) {
      if (!sectionIds.has(id)) throw new Error(`${song.id}: order refers to missing section ${id}`);
    }
    if (!song.rights || !song.authors?.length) throw new Error(`${song.id}: missing rights or authors`);
  }
  console.log(`hymns: ${data.songs.length} validated`);
}

const args = process.argv.slice(2);
const groups = args.map((arg) => arg.split("=")[0]);
const want = (name) => groups.length === 0 || groups.includes(name);
const bibleIds = args.find((arg) => arg.startsWith("bibles="))?.slice("bibles=".length).split(",");
if (want("bibles")) await fetchBibles(bibleIds);
if (want("books")) await fetchBooks();
if (want("hymns")) validateHymns();
