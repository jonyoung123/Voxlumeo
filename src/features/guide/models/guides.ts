import {
  BookOpen,
  Compass,
  Keyboard,
  Library,
  MonitorPlay,
  Music,
  Projector,
  Radio,
  ShieldCheck,
  type LucideIcon,
} from "lucide-react";
import { readHashValue } from "@/core/utils/hash";

/*
 * Built-in, step-by-step guides. Static, bundled content: no network, no
 * tracking of which guides were read.
 *
 * Honesty rule: a step whose feature is not in this build carries
 * `availableInPhase` (docs/architecture/implementation-plan.md) and is shown
 * as "Coming in Phase N". When a phase ships, remove the marker from its steps
 * and re-check the wording against the real UI.
 */

export const GUIDE_IDS = [
  "getting-started",
  "live-workspace",
  "bible",
  "music",
  "books",
  "obs-overlay",
  "projector",
  "shortcuts",
  "privacy",
] as const;

export type GuideId = (typeof GUIDE_IDS)[number];

export const DEFAULT_GUIDE: GuideId = "getting-started";

export interface GuideLink {
  /** Internal route, optionally with a Settings/Guide hash, e.g. "/settings#appearance". */
  href: string;
  label: string;
}

export interface GuideStep {
  title: string;
  body: string;
  tip?: string;
  link?: GuideLink;
  /** Set while the step's feature is not in this build. */
  availableInPhase?: number;
}

export interface Guide {
  id: GuideId;
  title: string;
  summary: string;
  icon: LucideIcon;
  steps: readonly GuideStep[];
}

export const GUIDES: readonly Guide[] = [
  {
    id: "getting-started",
    title: "Getting started",
    summary: "Find your way around Voxlumeo and set it up the way you like.",
    icon: Compass,
    steps: [
      {
        title: "Find your way around",
        body: "Live Workspace is your control room. Music, Bible and Books are tools you can use on their own, and Presentation manages what your audience sees. On a wide window they are in the sidebar; on a narrow one, in the tabs along the bottom.",
        tip: "Alt + 1 to 7 (⌥ Option on a Mac) jumps straight to each screen.",
      },
      {
        title: "Read the status at the top",
        body: "The top bar always shows whether the microphone is on, whether the audience output is blank or on air, and whether the broadcast overlay is running. Every status is written out in words, so you never have to rely on colour alone.",
      },
      {
        title: "Remember who is in control",
        body: "Voxlumeo suggests; you decide. Nothing it hears or suggests reaches your audience until you preview it and choose Go live.",
      },
      {
        title: "Make it comfortable",
        body: "Choose light or dark theme, a larger text size, the compact or desktop layout, and reduced motion. These change only the operator window, not what your audience sees.",
        link: { href: "/settings#appearance", label: "Open Appearance settings" },
      },
      {
        title: "Know what is stored",
        body: "Only your display preferences are kept on this device. There is no account, no history and no telemetry.",
        link: { href: "/settings#privacy", label: "Read the privacy summary" },
      },
    ],
  },
  {
    id: "live-workspace",
    title: "Run a live session",
    summary: "Listen, review suggestions and decide what your audience sees.",
    icon: Radio,
    steps: [
      {
        title: "Choose what to listen for",
        body: "In Live input, keep Auto to look for music, Scripture and books together, or switch types on and off. At least one type always stays on, and your choice stays the same when you move between screens.",
        link: { href: "/", label: "Open Live Workspace" },
      },
      {
        title: "Pick your input",
        body: "Select the microphone, audio interface or sound-desk feed to listen to, and check the level meter moves when someone speaks.",
        link: { href: "/settings#audio", label: "Audio input settings" },
        availableInPhase: 4,
      },
      {
        title: "Start listening",
        body: "Choose Start listening. A recording indicator and timer appear and stay visible. You can switch screens freely — listening continues until you pause or stop it.",
        availableInPhase: 4,
      },
      {
        title: "Review suggestions",
        body: "Possible matches appear in Suggestions, grouped by music, Scripture and books, with the words that matched and how strong the match is. Dismiss or snooze anything that's wrong — suggestions never take over the screen or steal your typing.",
        availableInPhase: 5,
      },
      {
        title: "Preview privately",
        body: "Choose Preview to see exactly how a passage or lyric will look. Preview is private: your audience can't see it.",
        availableInPhase: 3,
      },
      {
        title: "Go live",
        body: "When the preview is right, choose Go live. Use next and previous to move through verses or lines, Lock to stop anything replacing the current output, and Blank to clear the audience screen instantly.",
        tip: "Blank keeps listening running, and a blank broadcast overlay is fully transparent, so your camera stays visible.",
        availableInPhase: 3,
      },
      {
        title: "Stop when you're done",
        body: "Stop releases the microphone and clears the transcript and all suggestions. Whatever is currently on screen stays until you clear or replace it.",
        availableInPhase: 4,
      },
    ],
  },
  {
    id: "bible",
    title: "Read and find Scripture",
    summary: "Use the offline Bible reader and search, with or without listening.",
    icon: BookOpen,
    steps: [
      {
        title: "Open the Bible",
        body: "The Bible works fully offline. It doesn't need the microphone or a speech model.",
        link: { href: "/bible", label: "Open Bible" },
        availableInPhase: 2,
      },
      {
        title: "Choose an edition",
        body: "Pick from the bundled, licensed editions. Switching edition keeps your place when the verse exists in both.",
        availableInPhase: 2,
      },
      {
        title: "Go to a reference",
        body: "Type a reference such as “John 3:16” or “1 Cor 13”, or choose book, chapter and verse. The verse is highlighted within its chapter.",
        availableInPhase: 2,
      },
      {
        title: "Search by words",
        body: "Type a remembered phrase to find matching verses, with the matching words highlighted.",
        availableInPhase: 2,
      },
      {
        title: "Move around and adjust reading",
        body: "Step to the next or previous verse or chapter, even across books. Adjust text size, line spacing and reading width. Bookmark a verse if you want to come back to it.",
        availableInPhase: 2,
      },
      {
        title: "Show a verse to your audience",
        body: "Preview a verse or range, then choose Go live. If something is already on screen, it stays there until you replace it.",
        availableInPhase: 3,
      },
    ],
  },
  {
    id: "music",
    title: "Find songs and present lyrics",
    summary: "Search hymns and songs, then show lyrics line by line.",
    icon: Music,
    steps: [
      {
        title: "Search your song library",
        body: "Search the local hymn and song library by title, artist or a remembered line. It works offline.",
        link: { href: "/music", label: "Open Music" },
        availableInPhase: 2,
      },
      {
        title: "Add lyrics you're allowed to use",
        body: "Import authorized lyrics as TXT, LRC or JSON. Public projection of song lyrics usually needs a licence, even in a free app.",
        availableInPhase: 2,
      },
      {
        title: "Look up lyrics online (optional)",
        body: "Turn on online lyrics to search LRCLIB by title and artist. Only the title and artist are sent — never audio.",
        link: { href: "/settings#recognition", label: "Recognition settings" },
        availableInPhase: 6,
      },
      {
        title: "Identify a recording (optional)",
        body: "For recorded music only, you can opt in to an experimental fingerprint lookup. It can't recognise live singing or humming — for those, Voxlumeo matches the sung words against your library, or you search by hand.",
        availableInPhase: 6,
      },
      {
        title: "Present lyrics line by line",
        body: "Preview the song, choose Go live, then move through lines, verses and the chorus with next and previous. You stay in control of every change.",
        availableInPhase: 3,
      },
      {
        title: "Use timed lyrics only when they really match",
        body: "Lyrics follow the music automatically only for a recording with a reliable time position, and only if you turn it on. Otherwise you advance them yourself.",
        availableInPhase: 6,
      },
    ],
  },
  {
    id: "books",
    title: "Use your book library",
    summary: "Import books you're authorised to use, search them and present passages.",
    icon: Library,
    steps: [
      {
        title: "Import a book",
        body: "Add a TXT or DRM-free EPUB you are authorised to use. Files stay on this device and are never uploaded.",
        link: { href: "/books", label: "Open Books" },
        availableInPhase: 2,
      },
      {
        title: "Let it index",
        body: "Voxlumeo prepares the book for searching in the background. You can watch progress or cancel at any time.",
        availableInPhase: 2,
      },
      {
        title: "Search by title or passage",
        body: "Find a book by title or author, or search for a passage by its words. Results show the actual matching text and where it is in the book.",
        tip: "Voxlumeo only finds passages in books you have imported. It won't guess at books it doesn't have.",
        availableInPhase: 2,
      },
      {
        title: "Read",
        body: "Move by chapter and paragraph, and adjust text size and spacing.",
        availableInPhase: 2,
      },
      {
        title: "Show a passage",
        body: "Preview a passage you're permitted to show, then choose Go live. The title and author appear with it.",
        availableInPhase: 3,
      },
    ],
  },
  {
    id: "obs-overlay",
    title: "Add the overlay to OBS",
    summary: "Show approved lyrics, verses and quotes above your camera in OBS Studio.",
    icon: MonitorPlay,
    steps: [
      {
        title: "Turn on the broadcast overlay",
        body: "In Presentation, switch on Broadcast overlay. It runs on this computer only.",
        link: { href: "/presentation", label: "Open Presentation" },
        availableInPhase: 3,
      },
      {
        title: "Copy the Browser Source URL",
        body: "Choose Copy next to the overlay address. It starts with http://127.0.0.1 and contains a private access code.",
        tip: "Treat the address like a password. If you share it by mistake, generate a new one.",
        availableInPhase: 3,
      },
      {
        title: "Add a Browser source in OBS",
        body: "In OBS Studio, open your scene, then go to Sources → + → Browser. Use “Browser”, not “Media Source”, and leave “Local file” unticked.",
        availableInPhase: 3,
      },
      {
        title: "Paste the URL and set the size",
        body: "Paste the address into URL, and set Width and Height to match your canvas — for example 1920 × 1080.",
        availableInPhase: 3,
      },
      {
        title: "Put it above your camera",
        body: "In the Sources list, drag the browser source above your camera or video and make sure it's visible. You can move and resize it in OBS.",
        availableInPhase: 3,
      },
      {
        title: "Test it",
        body: "Take a verse live and check it appears over the camera. Then choose Blank: the overlay should vanish completely, leaving just the camera.",
        availableInPhase: 3,
      },
    ],
  },
  {
    id: "projector",
    title: "Use a projector or second screen",
    summary: "Open a full-screen audience window on another display.",
    icon: Projector,
    steps: [
      {
        title: "Connect the display",
        body: "Connect the projector or second monitor and make sure your computer detects it.",
        availableInPhase: 3,
      },
      {
        title: "Open the audience window",
        body: "In Presentation, open the audience window and choose which display it should use.",
        link: { href: "/presentation", label: "Open Presentation" },
        availableInPhase: 3,
      },
      {
        title: "Go full screen",
        body: "Switch the audience window to full screen. Press Esc to leave full screen. The operator window stays on your main screen.",
        availableInPhase: 3,
      },
      {
        title: "Close or reopen safely",
        body: "Closing the audience window doesn't stop listening. When you reopen it, it starts blank until you choose what to show.",
        availableInPhase: 3,
      },
    ],
  },
  {
    id: "shortcuts",
    title: "Keyboard shortcuts",
    summary: "Move around quickly without the mouse.",
    icon: Keyboard,
    steps: [
      {
        title: "Switch screens",
        body: "Press Alt (⌥ Option on a Mac) with 1 to 7: Live Workspace, Music, Bible, Books, Presentation, Settings and this Guide.",
        link: { href: "/settings#shortcuts", label: "See all shortcuts" },
      },
      {
        title: "Type without surprises",
        body: "Shortcuts are paused while you are typing in a search box or field, so typing never triggers an action.",
      },
      {
        title: "Skip to the content",
        body: "Press Tab once after a page loads to reveal “Skip to content”, then Enter to jump past the navigation.",
      },
      {
        title: "Control the output from the keyboard",
        body: "Take live, next and previous line or verse, blank and dismiss will have their own shortcuts. They will always need a deliberate key press.",
        availableInPhase: 3,
      },
    ],
  },
  {
    id: "privacy",
    title: "Privacy and your data",
    summary: "What Voxlumeo hears, what it keeps, and what it never does.",
    icon: ShieldCheck,
    steps: [
      {
        title: "Listening only starts when you choose",
        body: "Voxlumeo never listens on its own or at startup. A visible indicator shows whenever the microphone is on.",
      },
      {
        title: "Audio stays in memory",
        body: "Audio and transcripts are processed on this device, kept in memory only, and cleared when you stop.",
      },
      {
        title: "No history",
        body: "Voxlumeo keeps no record of what it heard, suggested or presented.",
      },
      {
        title: "Nothing goes online without asking",
        body: "Bible, book and hymn matching happen on this device. Online music lookups are off until you agree, and they tell you what will be sent.",
      },
      {
        title: "Tell the people you're recording",
        body: "A microphone can pick up other people. Let them know, and get permission where it's needed.",
        link: { href: "/settings#privacy", label: "Privacy settings" },
      },
    ],
  },
];

export function isGuideId(value: string): value is GuideId {
  return (GUIDE_IDS as readonly string[]).includes(value);
}

export function parseGuideHash(hash: string): GuideId | null {
  const value = readHashValue(hash);
  return isGuideId(value) ? value : null;
}

export function getGuide(id: GuideId): Guide {
  return GUIDES.find((guide) => guide.id === id)!;
}

export type GuideAvailability =
  | { status: "available" }
  | { status: "partial"; nextPhase: number }
  | { status: "planned"; phase: number };

/** Whether a guide can be followed in this build, derived from its steps. */
export function guideAvailability(guide: Guide): GuideAvailability {
  const phases = guide.steps.map((step) => step.availableInPhase).filter((phase): phase is number => phase !== undefined);
  if (phases.length === 0) return { status: "available" };
  const earliest = Math.min(...phases);
  if (phases.length === guide.steps.length) return { status: "planned", phase: earliest };
  return { status: "partial", nextPhase: earliest };
}

export function availabilityLabel(availability: GuideAvailability): string {
  switch (availability.status) {
    case "available":
      return "Available now";
    case "partial":
      return `Partly available · more in Phase ${availability.nextPhase}`;
    case "planned":
      return `Coming in Phase ${availability.phase}`;
  }
}

export function nextGuide(id: GuideId): Guide | undefined {
  const index = GUIDE_IDS.indexOf(id);
  return index >= 0 && index < GUIDE_IDS.length - 1 ? getGuide(GUIDE_IDS[index + 1]) : undefined;
}
