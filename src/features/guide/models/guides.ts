import {
  BookOpen,
  Compass,
  Keyboard,
  Library,
  MonitorPlay,
  Music,
  Network,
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
  "ndi-output",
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
      },
      {
        title: "Start listening",
        body: "Choose Start listening. The first time, macOS asks for microphone access. A listening indicator and timer appear in the header and stay visible. You can switch screens freely: listening continues until you pause or stop it. If the input is unplugged, the session pauses as “Input lost” so you can resume or pick another input.",
        tip: "Under the meter, “Sounds like” shows whether Voxlumeo hears speech, music or singing. It only decides what to work on first — speech is always transcribed — and the built-in version is an estimate. A more accurate optional classifier (YAMNet) can be downloaded in Settings › Recognition.",
      },
      {
        title: "Review suggestions",
        body: "Speech is transcribed on this computer (download a speech model once in Settings › Recognition). When the words match a Bible passage, a hymn in your library or an indexed book, a card appears in Suggestions with the actual text, what was heard and how strong the match is. A called reference like “John chapter three” appears within a second or two, while the speaker is still talking, and the card updates to the verse when it is called. Quotations without a reference appear once enough words are heard. Dismiss (Alt + D) or snooze anything that's wrong. Suggestions never take over the screen or steal your typing.",
        tip: "Ordinary speech produces no suggestions. If a quotation isn't found, search for it by hand in Bible, Music or Books.",
      },
      {
        title: "Preview privately",
        body: "Choose Preview on a verse, song or passage to see exactly how it will look on the overlay. Preview is private: your audience can't see it. Queue keeps approved items ready for later.",
      },
      {
        title: "Adjust the verses or the wording",
        body: "For a Bible passage, open Change passage in the preview: change Book, Chapter or Verses and choose Show, for example when the pastor called the chapter and you pick the verse. To change the words themselves, open Edit wording, edit and choose Use this wording. Both boxes open and close with a click and stay as you left them. Edited text is marked in the preview, and Original wording puts it back.",
      },
      {
        title: "Make a column wider or narrower",
        body: "On a wide screen, drag the thin bar between two columns to make Live input or Preview & program wider; Suggestions takes the rest. You can also focus the bar and use the Left and Right arrow keys (Shift for bigger steps). Double-click a bar to put that column back to its usual width. Your widths are remembered on this computer.",
      },
      {
        title: "Go live",
        body: "When the preview is right, choose Take live. Use Next and Previous to move through verses or lines (for Scripture they carry on verse by verse to the end of the chapter), Lock to stop anything replacing the current output, and Blank to clear the audience screen instantly. Turn on Follow along to let Voxlumeo move to the line being sung or the verse being read; anything you do yourself pauses it for 5 seconds.",
        tip: "Blank keeps listening running, and a blank broadcast overlay is fully transparent, so your camera stays visible.",
      },
      {
        title: "Stop when you're done",
        body: "Stop releases the microphone and clears the transcript and all suggestions. Whatever is currently on screen stays until you clear or replace it.",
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
      },
      {
        title: "Choose an edition",
        body: "Pick one of the bundled public-domain editions: WEB, BSB, KJV, ASV, BBE, Darby, YLT or Webster. Switching edition keeps your book and chapter.",
      },
      {
        title: "Add licensed versions (optional)",
        body: "Copyrighted translations such as NLT or AMP can't be bundled. To use them, turn on Online Bible versions in Settings › Content and add your own free API.Bible key. They then appear in the edition list marked “(online)”. They need an internet connection, and projecting them may need the publisher's permission.",
        link: { href: "/settings#content", label: "Open Content settings" },
      },
      {
        title: "Go to a reference",
        body: "Choose book and chapter, or type a reference such as “John 3 16” or “first Corinthians 13” in Search and choose Open in reader. The verses are highlighted within their chapter.",
      },
      {
        title: "Search by words",
        body: "Type a remembered phrase in Search to find matching verses, with the matching words highlighted and a label saying how close the match is. If nothing matches closely, Voxlumeo says so instead of guessing.",
      },
      {
        title: "Move around and adjust reading",
        body: "Step to the next or previous chapter, even across books. Open Reading settings to adjust text size, width and line spacing. Bookmark a verse if you want to come back to it.",
      },
      {
        title: "Show a verse to your audience",
        body: "Select a verse (Shift-click another to select a range), then choose Preview, Queue or Go live. If something is already on screen, it stays there until you replace it.",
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
        body: "Filter the library by title or author, or use Find a song to search for a remembered line. It works offline.",
        link: { href: "/music", label: "Open Music" },
      },
      {
        title: "Add lyrics you're allowed to use",
        body: "In Add lyrics, paste the words (a blank line between verses) or import a TXT or LRC file. Public projection of song lyrics usually needs a licence, even in a free app.",
        link: { href: "/music", label: "Open Music" },
      },
      {
        title: "Song not found? Search the web, then paste",
        body: "When a search finds nothing, choose Search the web. Your browser opens a search for the title and artist. Copy the words from a source you trust, come back and paste them. Voxlumeo doesn't read web pages or AI answers itself, and those can be wrong, so check every line before you present it.",
      },
      {
        title: "Import from CCLI SongSelect",
        body: "If your church has a CCLI licence, download a song from SongSelect as Lyrics (.txt) or the SongSelect file (.usr), then import it under Add lyrics › File, or paste the lyrics text. The writers, copyright and CCLI numbers come with it and appear on the song's first slide.",
      },
      {
        title: "Look up lyrics online (optional)",
        body: "In Music, turn on online lookup to search LRCLIB by title and artist. Only the title and artist you type are sent — never audio. Preview the lyrics, and add them to your library only if you have the right to use them.",
        link: { href: "/music", label: "Open Music" },
      },
      {
        title: "Identify a recording (optional)",
        body: "For recorded music only, you can opt in to an experimental fingerprint lookup through SongRec, which you install yourself. While listening, choose Identify: a fingerprint of the last 10 seconds is sent once. If you also turn on “Identify automatically when music plays” in Settings › Recognition, it asks by itself after about 8 seconds of music and checks again every minute while the music continues, so a new song in a medley is picked up (at most 40 requests an hour). If it names the wrong song, choose Wrong song next to it (or dismiss its card): it forgets that answer for the session and tries again from the next 8 seconds of music. It can't recognise live singing or humming — for those, Voxlumeo matches the sung words against your library, or you search by hand.",
      },
      {
        title: "Present lyrics line by line",
        body: "Choose how many lines appear per screen, then Preview or Go live. Move through the song with Next and Previous in Presentation or with Alt + arrow keys. Nothing advances on its own unless you turn on Follow along.",
      },
      {
        title: "Let Voxlumeo follow the singing",
        body: "Once a song is live, turn on Follow along under Program. While listening, Voxlumeo finds the lines being sung, wherever they are in the song, moves to the next lines as it hears the end of the current ones, and back if the singers repeat a part. If the song has timed lyrics, it then follows the recording's timing from the line it found (nudge ±0.25 s if needed). Press Next, Previous or anything else yourself and it waits: after 5 seconds without a change from you, it carries on from where you left it. It pauses while the output is blank or locked, and it never switches to a different song.",
        tip: "It follows the words it hears, so it works best when the voices are clear over the music. Two lines per screen gives it more to go on.",
      },
      {
        title: "Use timed lyrics only when they really match",
        body: "Songs with timed (LRC) lyrics can follow a recording: once the song is live, press “Follow timing from this line” as that line starts, and nudge ±0.25 s if needed. Moving a line by hand stops it at once. For live singing, advance lines yourself.",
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
      },
      {
        title: "Let it index",
        body: "Voxlumeo indexes the book as it imports. A large book can take a few seconds. Remove it from the reader when you no longer need it.",
      },
      {
        title: "Search by title or passage",
        body: "Open a book from the library, or search for a passage by its words. Results show the actual matching text and its chapter and paragraph.",
        tip: "Voxlumeo only finds passages in books you have imported. It won't guess at books it doesn't have.",
      },
      {
        title: "Read",
        body: "Move by chapter, select paragraphs, and adjust text size and spacing in Reading settings.",
      },
      {
        title: "Show a passage",
        body: "Select up to ten paragraphs you are permitted to show, then choose Preview or Go live. The title and author appear with it.",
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
        body: "In Presentation, choose Start overlay. It runs on this computer only and starts again automatically next time until you stop it.",
        link: { href: "/presentation", label: "Open Presentation" },
      },
      {
        title: "Copy the Browser Source URL",
        body: "Choose Copy next to the overlay address. It starts with http://127.0.0.1 and contains a private access code.",
        tip: "Treat the address like a password. If you share it by mistake, choose New access key.",
      },
      {
        title: "Add a Browser source in OBS",
        body: "In OBS Studio, open your scene, then go to Sources → + → Browser. Use “Browser”, not “Media Source”, and leave “Local file” unticked.",
      },
      {
        title: "Paste the URL and set the size",
        body: "Paste the address into URL, and set Width and Height to match your canvas — for example 1920 × 1080.",
      },
      {
        title: "Put it above your camera",
        body: "In the Sources list, drag the browser source above your camera or video and make sure it's visible. You can move and resize it in OBS.",
      },
      {
        title: "Test it",
        body: "Take a verse live and check it appears over the camera. Then choose Blank: the overlay should vanish completely, leaving just the camera.",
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
      },
      {
        title: "Open the audience window",
        body: "In Presentation, choose the display under Projector window, then Open projector.",
        link: { href: "/presentation", label: "Open Presentation" },
      },
      {
        title: "Go full screen",
        body: "Leave Fullscreen on to fill the display. Press Esc in the projector window to leave full screen. The operator window stays on your main screen.",
      },
      {
        title: "Close or reopen safely",
        body: "Closing the audience window doesn't stop listening. When you reopen it, it starts blank until you choose what to show.",
      },
    ],
  },
  {
    id: "ndi-output",
    title: "Send to vMix or OBS with NDI®",
    summary: "Send approved content as a transparent video source on your local network (optional).",
    icon: Network,
    steps: [
      {
        title: "Decide if you need it",
        body: "Use NDI when OBS, vMix, Wirecast or Tricaster runs on another computer on the same network. If OBS runs on this computer, the OBS overlay is simpler and needs no plugin.",
        link: { href: "/guide#obs-overlay", label: "OBS overlay guide" },
      },
      {
        title: "Install the NDI runtime",
        body: "NDI needs a free runtime from NDI on both computers; Voxlumeo doesn't bundle it. On this computer, in Presentation › NDI output, choose Get the NDI runtime, install it, then choose Check again.",
        link: { href: "/presentation", label: "Open Presentation" },
      },
      {
        title: "Start NDI output on this computer",
        body: "In Presentation › NDI output, choose Start NDI output and leave Voxlumeo open; the source exists only while it is sending. If your Mac asks whether Voxlumeo may find devices on your local network, choose Allow (it may not ask; see “If it doesn't appear”). The panel then shows the source name to look for, such as “STUDIO-MAC.LOCAL (Voxlumeo Program)”, and this computer's network address.",
        tip: "While it's on, any device on your network can see the source. It only ever carries what you take live.",
        link: { href: "/presentation", label: "Open Presentation" },
      },
      {
        title: "Put both computers on the same network",
        body: "Connect the Voxlumeo computer and the OBS or vMix computer to the same router: the same Wi-Fi (not a guest network) or, more reliably, a network cable. Their addresses usually start the same way, for example 192.168.0.x on both.",
      },
      {
        title: "Prepare the OBS computer",
        body: "On the computer running OBS, install the free NDI runtime and the DistroAV plugin, then restart OBS. To confirm both work: in OBS, Sources › + should list “NDI Source” (DistroAV only offers it when it found the runtime; otherwise OBS warns about the runtime when it starts). On Windows, set the network to Private and allow OBS through Windows Defender Firewall when it asks.",
      },
      {
        title: "Add the source in OBS",
        body: "In OBS, choose Sources › + › NDI Source, give it a name, and pick the Voxlumeo source from the Source name list (it can take a few seconds to appear). Put it above your camera. In vMix, choose Add Input › NDI and pick the same name.",
      },
      {
        title: "If it doesn't appear",
        body: "First check the computers can reach each other. On a Windows OBS computer, open PowerShell and run Test-NetConnection followed by the address shown in Voxlumeo's NDI panel and -Port 5961 (for example: Test-NetConnection 192.168.0.154 -Port 5961). “TcpTestSucceeded : True” means the network is fine; False means they're on different networks, or a router or firewall is in the way. Some routers stop computers finding each other even when they can connect: install NDI Tools (a separate free download from ndi.video/tools, not part of DistroAV) on the OBS computer, open NDI Access Manager › Remote Sources, add that address, save, and restart OBS. NDI Studio Monitor (NDI Video Monitor on a Mac), also in NDI Tools, shows whether that computer can see Voxlumeo at all; pick the Voxlumeo source in it and take a verse live, because a blank program is sent as a transparent (empty-looking) picture. Voxlumeo's NDI panel shows “Sending · 1 receiver” while it is connected. If OBS runs on a Mac, that Mac's System Settings › Privacy & Security › Local Network must allow OBS and NDI Video Monitor, or macOS hides every NDI source from them. On this Mac, System Settings › Privacy & Security › Local Network should allow Voxlumeo; during development the terminal or code editor running it is listed instead, and macOS may not ask.",
      },
      {
        title: "Test it",
        body: "Take a verse live and check it appears with a transparent background; Voxlumeo's NDI panel shows the number of connected receivers. Choose Blank: the source becomes fully transparent. NDI® is a registered trademark of Vizrt NDI AB (ndi.video).",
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
        body: "Take live is Ctrl + Enter (⌘ Return on a Mac). Alt + ← and → move the live output, Alt + ↑ and ↓ move the preview, Alt + B blanks or restores and Alt + L locks. Each needs a modifier key.",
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
