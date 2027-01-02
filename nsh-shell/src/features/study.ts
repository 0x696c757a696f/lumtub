// 精学 and 跟读 on the watch page (lib/app/study_actions.dart, the shadowing
// half of lib/app/learning_actions.dart): the subtitle lines of the video,
// the study going on and the learner's takes. What each step does is the
// Rust side's (`Study`, `Shadow`); this moves the player as it says and
// keeps what the drawer and the bar draw.
import {saveExport} from '../app/save-export';
import {cleanup, effect, platform, resource, signal, untracked} from 'nsh';
import {
  Shadow,
  Study,
  SubtitleList,
  type LineSpan,
  type ShadowShape,
  type StudyIdle,
  type StudyMove,
  type StudyView,
  type SubtitleLine,
  WordCards,
} from 'lumtub-native';
import {tr, trMessage, trFileMessage} from '../app/l10n';
import {lineAround} from '../app/line-player';
import {incognito, subtitleListMode} from '../app/preferences';
import {subtitlesGrown} from '../app/speech';
import {learningState} from '../app/learning';
import {showLocked} from '../app/learning-buy';
import {say} from '../app/say';

/** What the page lends the study: the video and the player. */
export interface StudyHost {
  id: () => string;
  title: () => string;
  live: () => boolean;
  /** The video's source and the places of its subtitles (-1 for none). */
  source: () => number;
  first: () => number;
  second: () => number;
  chapters: () => number[];
  position: () => number;
  playing: () => boolean;
  speed: () => number;
  volume: () => number;
  seek: (seconds: number) => void;
  command: (name: string, args: object) => void;
  /** Ends an A-B or line loop. */
  clearLoop: () => void;
  /** Sets the speed without keeping it for the channel. */
  slow: (rate: number) => void;
}

/** What the shadowing is doing now. */
export type ShadowStage = 'idle' | 'recording' | 'original' | 'mine';

/** A forgotten recording stops by itself, in ms. */
export const LONGEST = 120_000;
/** How long the cut of a line is waited for, in ms. */
const CUTTING = 25_000;
/** How often the position reaches the study while it runs, in ms. */
const WATCHING = 40;
/** How long after no lines came they are asked for again, and how often. */
const LINES_AGAIN = 5000;
const LINE_TRIES = 12;
/** How much before a line's start replaying it begins, in seconds. */
const REPLAY_EARLY = 0.08;

/** Says why no recording began: [failed], as `Shadow.start` tells it. */
export function sayNotRecording(failed: string): void {
  say(
    failed === 'denied'
      ? tr("Lumtub can't use the microphone. Allow it in the system settings.")
      : tr('Could not start recording: {0}', failed),
  );
}

/** Seconds as the study shows them ("1:05", "1:02:03"). */
export function studyClock(seconds: number): string {
  const s = Math.floor(seconds);
  const two = (n: number) => String(n).padStart(2, '0');
  return s >= 3600
    ? `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}`
    : `${Math.floor(s / 60)}:${two(s % 60)}`;
}

const pause = (ms: number) => new Promise<void>(done => setTimeout(done, ms));

export function createStudy(host: StudyHost) {
  const lines = signal<SubtitleLine[]>([]);
  const view = signal<StudyView | undefined>(undefined);
  const idle = signal<StudyIdle | undefined>(undefined);
  const stage = signal<ShadowStage>('idle');
  /** Goes up with each take, so what is drawn of it is read again. */
  const takes = signal(0);
  let before: number | undefined;
  let serial = 0;
  /** Goes up with another video and as the page closes: what was awaited
   * since before is dropped. */
  let visit = 0;
  let limit: ReturnType<typeof setTimeout> | undefined;
  let recorded: LineSpan | undefined;
  const cutting = new Map<number, () => void>();

  const refresh = () => {
    const now = Study.view() ?? undefined;
    view.set(now);
    idle.set(
      now ? undefined : (Study.idle(host.id(), host.chapters()) ?? undefined),
    );
    // 跟读 plays slower; leaving it, the speed before comes back.
    if (now?.slow) {
      before ??= host.speed();
      if (host.speed() !== now.slowRate) host.slow(now.slowRate);
    } else if (before !== undefined) {
      host.slow(before);
      before = undefined;
    }
    host.command('progressEvery', {ms: now ? WATCHING : 250});
  };
  /** Moves the player as a step says, then draws what changed. */
  const apply = (move: StudyMove | null) => {
    refresh();
    if (!move) return;
    if (move.seek != null) host.seek(move.seek);
    if (move.play && !host.playing()) host.command('pause', {on: false});
    if (move.pause) host.command('pause', {on: true});
  };

  const read = resource(
    () =>
      [
        host.id(),
        host.source(),
        host.first(),
        host.second(),
        subtitleListMode(),
        host.live(),
        subtitlesGrown(),
      ] as const,
    async ([id, source, first, second, mode, live]): Promise<SubtitleLine[]> =>
      id && !live && (first >= 0 || second >= 0)
        ? SubtitleList.lines(source, first, second, mode, false).catch(() => [])
        : [],
  );
  effect(() => {
    const rows = read() ?? [];
    untracked(() => {
      lines.set(rows);
      Study.setLines(
        host.id(),
        rows.map(l => l.start),
        rows.map(l => l.end),
        rows.map(l => l.text),
      );
      refresh();
    });
  });
  /** Whether there is a subtitle whose lines could be read. */
  const readable = () =>
    Boolean(host.id()) &&
    !host.live() &&
    (host.first() >= 0 || host.second() >= 0);
  // Lines that did not come (yet) are asked for again, a few times.
  let asked = '';
  let tries = 0;
  effect(() => {
    if (read.loading() || (read()?.length ?? 0) > 0 || !readable()) return;
    const of = `${host.source()} ${host.first()} ${host.second()}`;
    if (of !== asked) tries = 0;
    asked = of;
    if (tries >= LINE_TRIES) return;
    const timer = setTimeout(() => {
      tries += 1;
      read.refetch();
    }, LINES_AGAIN);
    cleanup(() => clearTimeout(timer));
  });
  // Another video ends the study of the last and the takes of it.
  let video = untracked(host.id);
  effect(() => {
    const now = host.id();
    if (now === video) return;
    video = now;
    untracked(() => {
      serial += 1;
      visit += 1;
      if (limit) clearTimeout(limit);
      once = undefined;
      stage.set('idle');
      void Shadow.forget();
      // The new video keeps its own speed: nothing to give back.
      before = undefined;
      Study.stop();
      refresh();
    });
  });
  cleanup(() => {
    serial += 1;
    visit += 1;
    if (limit) clearTimeout(limit);
    Study.clear();
    void Shadow.forget();
    host.command('progressEvery', {ms: 250});
  });

  /** Starts studying at the unit the position is in, or where it stopped
   * with `resume`, or from the start. */
  function start(options: {resume?: boolean; fromStart?: boolean} = {}) {
    if (host.live())
      return say(tr('Study mode works on videos, not live streams'));
    if (!learningState().unlocked)
      return showLocked(tr('Study mode is part of the learning pack'));
    // Just after subtitles are turned on, their lines are still coming.
    if (lines().length === 0 && readable() && read.loading()) {
      const of = visit;
      void (async () => {
        for (let waited = 0; waited < 3000 && read.loading(); waited += 100)
          await pause(100);
        await pause(0);
        if (visit === of) begin(options);
      })();
      return;
    }
    begin(options);
  }
  function begin(options: {resume?: boolean; fromStart?: boolean}) {
    const move = Study.begin(
      host.id(),
      host.title(),
      host.chapters(),
      host.position(),
      options.resume ?? false,
      options.fromStart ?? false,
      incognito(),
    );
    if (!move) return say(tr('Turn on a subtitle first'));
    // A loop would keep jumping back out of the step.
    host.clearLoop();
    apply(move);
  }

  /** The line [hear] plays, and whether playback has come to it yet. */
  let once: {start: number; end: number; reached: boolean} | undefined;
  const unhear = () => {
    once = undefined;
    host.command('progressEvery', {ms: view() ? WATCHING : 250});
  };
  /** Plays the line said at [at] seconds once and pauses as it ends
   * (`playLineOnce`). */
  function hear(at: number) {
    const line = lines()[lineAround(lines(), at)];
    if (!line) return;
    const start = Math.max(0, line.start - REPLAY_EARLY);
    once = {start, end: line.end, reached: false};
    host.command('progressEvery', {ms: WATCHING});
    host.seek(start);
    if (!host.playing()) host.command('pause', {on: false});
  }
  /** Ends the line [hear] plays once playback is past it. */
  function heardTo(position: number) {
    if (!once) return;
    // A position from before the seek landed says nothing about the line.
    once.reached ||= position >= once.start - 1 && position < once.end;
    if (!once.reached || position < once.end) return;
    const past = position > once.end + 2;
    unhear();
    // Moved well past the line by other means: nothing to stop.
    if (!past) host.command('pause', {on: true});
  }

  /** The line [skip] lines from where playback is: -1 the one before, 0
   * this one, 1 the next. */
  const lineAt = (skip: number) =>
    Study.line(host.position(), skip) ?? undefined;

  /** Cuts the sound of [line] out of the video's cache; whether it was. */
  function cut(line: LineSpan): Promise<boolean> {
    return new Promise(done => {
      const timer = setTimeout(
        () => (cutting.delete(line.start), done(false)),
        CUTTING,
      );
      cutting.set(line.start, () => (clearTimeout(timer), done(true)));
      host.command('lineSound', {start: line.start, end: line.end});
    });
  }

  /** 本句原声: [line] drawn as the video says it, with its take beside it;
   * none when the video's cache no longer holds it. */
  async function shape(line: LineSpan): Promise<ShadowShape | null> {
    const tongue =
      WordCards.line(lines()[line.index]?.text ?? '')?.find(w => w.isWord)
        ?.language ?? '';
    return (
      (await Shadow.shape(line.start, tongue)) ??
      ((await cut(line)) ? Shadow.shape(line.start, tongue) : null)
    );
  }

  async function record() {
    if (stage() === 'recording') return stopRecording();
    if (stage() !== 'idle') return stopComparing();
    const line = lineAt(0);
    if (!line) return say(tr('Turn on a subtitle first'));
    if (host.playing()) host.command('pause', {on: true});
    const of = visit;
    const failed = await Shadow.start(line.start);
    // The microphone may have opened after the study let it go.
    if (of !== visit) return void Shadow.forget();
    if (failed) return sayNotRecording(failed);
    recorded = line;
    stage.set('recording');
    limit = setTimeout(() => void stopRecording(), LONGEST);
  }

  async function stopRecording() {
    if (stage() !== 'recording') return;
    if (limit) clearTimeout(limit);
    const line = recorded;
    const of = visit;
    const seconds = await Shadow.stop();
    if (of !== visit) return;
    stage.set('idle');
    if (seconds === null || !line)
      return say(tr('Nothing was recorded. Check the microphone.'));
    takes.set(takes() + 1);
    // The line was just played, so the video's cache still holds it.
    void cut(line);
    await compare(line.start);
  }

  /** Plays [start]'s line (the one recorded last without it), then its take. */
  async function compare(start = Shadow.last()) {
    const line = lines().find(l => l.start === start);
    if (start === null || !line || stage() === 'recording') return;
    const mine = (serial += 1);
    const current = () => mine === serial;
    if (stage() !== 'idle') Shadow.quiet();
    stage.set('original');
    const from = Math.max(0, line.start - REPLAY_EARLY);
    host.seek(from);
    if (!host.playing()) host.command('pause', {on: false});
    // By the position, not the clock: a seek may have to buffer first.
    host.command('progressEvery', {ms: WATCHING});
    const length = ((line.end - from) / Math.max(0.25, host.speed())) * 1000;
    const deadline = Date.now() + 2 * length + 3000;
    let reached = false;
    while (current() && Date.now() < deadline) {
      await pause(WATCHING);
      const at = host.position();
      reached ||= at >= from - 1 && at < line.end;
      if (reached && at >= line.end) break;
    }
    if (!current()) return;
    host.command('progressEvery', {ms: view() ? WATCHING : 250});
    host.command('pause', {on: true});
    stage.set('mine');
    const failed = Shadow.hear(start, host.volume());
    if (failed) say(trMessage(failed));
    else await pause(Shadow.lengthOf(start) * 1000 + 300);
    if (current()) stage.set('idle');
  }

  function stopComparing() {
    serial += 1;
    stage.set('idle');
    Shadow.quiet();
    if (host.playing()) host.command('pause', {on: true});
  }

  /** Saves the recording as one file: `what` 0 only mine, 1 the line then
   * mine, 2 every line recorded. */
  async function save(what: number) {
    const last = Shadow.last();
    // The video's sound of each line, cut out where it was not yet.
    const rows =
      what === 0
        ? []
        : lines().flatMap((l, index) =>
            (what === 2 ? Shadow.has(l.start) : l.start === last) &&
            !Shadow.sounded(l.start)
              ? [{index, start: l.start, end: l.end, seek: l.start}]
              : [],
          );
    const of = visit;
    await Promise.all(rows.map(cut));
    if (of !== visit) return;
    try {
      const saved = await Shadow.export(what, host.id());
      // Nothing back is a cancel, but not from the iPhone's share sheet.
      if (!(await saveExport(saved.path)) && platform.os !== 'ios') return;
      say(
        saved.partial
          ? tr(
              'Some lines are no longer buffered, so only your recording is saved for them.',
            )
          : tr('Recording saved'),
      );
    } catch (e) {
      say(tr('Export failed: {0}', trFileMessage(e)));
    }
  }

  return {
    lines,
    view,
    idle,
    stage,
    takes,
    refresh,
    start,
    lineAt,
    hear,
    shape,
    record,
    compare,
    save,
    /** The lines' cut finished (the player's `lineSound`). */
    cut: (e: {start: number; ok: boolean}) => {
      cutting.get(e.start)?.();
      cutting.delete(e.start);
    },
    stop() {
      Study.stop();
      apply(null);
    },
    forget() {
      Study.forget(host.id());
      apply(null);
    },
    goTo: (step: number) => apply(Study.goTo(step)),
    skip: () => apply(Study.skip()),
    replay: () => apply(Study.replay(host.position())),
    reveal() {
      Study.reveal();
      apply(null);
    },
    toggleHard() {
      Study.toggleHard(host.position());
      apply(null);
    },
    longer: () => apply(Study.longer()),
    nextLine: () => apply(Study.nextLine()),
    rate: (percent: number) => apply(Study.rate(percent)),
    nextUnit: () => apply(Study.nextUnit()),
    setUnitLength: (seconds: number) =>
      apply(Study.setUnitLength(seconds, host.chapters(), host.playing())),
    setSlowRate(rate: number) {
      Study.setSlowRate(rate);
      apply(null);
    },
    /** Called with each position while playing. */
    tick(position: number) {
      heardTo(position);
      if (view() && host.playing()) apply(Study.tick(position, host.speed()));
    },
  };
}

/** The study and shadowing of a watch page. */
export type LearningStudy = ReturnType<typeof createStudy>;
