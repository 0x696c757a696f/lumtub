import {Image, signal, token, View} from 'nsh';
import {currentWindow, type WindowControl} from 'nsh/desktop';
import {tr} from '../app/l10n';
import {skinSurface, tint, tip} from '../ui';

/** The signs the window buttons carry (lib/ui/skin_chrome.dart `_Glyph`). */
type Glyph = 'minimize' | 'maximize' | 'restore' | 'close';

/** Whether the pointer is over any of the window buttons: skins whose signs
 * show only under the pointer show them on all three at once. */
const groupHovered = signal(false);

/** A sign as an SVG the size of the button, drawn as `_GlyphPainter` draws
 * it: Windows' signs, the fine round-button ones (`small`) or the plain
 * boxes of the classic desktops (`classic`). */
function glyphSvg(
  glyph: Glyph,
  color: string,
  w: number,
  h: number,
  look: 'normal' | 'small' | 'classic',
): string {
  const cx = w / 2;
  const cy = h / 2;
  const line = (
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    width: number,
    cap = 'butt',
  ) =>
    `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${color}" stroke-width="${width}" stroke-linecap="${cap}"/>`;
  const box = (x: number, y: number, bw: number, bh: number, width: number) =>
    `<rect x="${x}" y="${y}" width="${bw}" height="${bh}" fill="none" stroke="${color}" stroke-width="${width}"/>`;
  let body = '';
  if (look === 'classic') {
    const left = 2.5;
    const top = 2.5;
    const bw = w - 5;
    const bh = h - 5;
    if (glyph === 'maximize' || glyph === 'restore')
      body = box(left, top, bw * 0.55, bh * 0.55, 1);
    else if (glyph === 'minimize')
      body =
        line(left, cy - 1.5, left + bw, cy - 1.5, 1) +
        line(left, cy + 1.5, left + bw, cy + 1.5, 1);
  } else if (look === 'small') {
    const r = Math.min(w, h) * 0.21;
    const width = Math.max(1.1, Math.min(w, h) / 12);
    if (glyph === 'close')
      body =
        line(cx - r, cy - r, cx + r, cy + r, width, 'round') +
        line(cx + r, cy - r, cx - r, cy + r, width, 'round');
    else body = line(cx - r * 1.2, cy, cx + r * 1.2, cy, width, 'round');
    if (glyph === 'maximize' || glyph === 'restore')
      body += line(cx, cy - r * 1.2, cx, cy + r * 1.2, width, 'round');
  } else {
    const s = 5;
    if (glyph === 'minimize')
      body = line(cx - s, cy + s * 0.6, cx + s, cy + s * 0.6, 2);
    else if (glyph === 'maximize')
      body =
        box(cx - s, cy - s, s * 2, s * 2, 1.4) +
        line(cx - s, cy - s + 1, cx + s, cy - s + 1, 2);
    else if (glyph === 'restore')
      body =
        box(cx - s, cy - s + 3, s * 2 - 3, s * 2 - 3, 1.4) +
        `<path d="M${cx - s + 3} ${cy - s + 3}V${cy - s}H${cx + s}V${cy + s - 3}H${cx + s - 3}" fill="none" stroke="${color}" stroke-width="1.4"/>`;
    else
      body =
        line(cx - s, cy - s, cx + s, cy + s, 1.6) +
        line(cx + s, cy - s, cx - s, cy + s, 1.6);
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">${body}</svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

/** One window button drawn as the skin's (`_WindowButton`): its own look
 * per button, hover and pressed; without one, a plain wash under the
 * pointer, red under close. The platform carries out its press and
 * hit-tests it as that button (`windowControl`). */
function WindowButton(props: {
  control: WindowControl;
  glyph: () => Glyph;
  label: () => string;
}) {
  const hovered = signal(false);
  const pressed = signal(false);
  const close = props.control === 'close';
  const part = `${props.control}Button`;
  const look = skinSurface(() =>
    pressed() ? `${part}:pressed` : hovered() ? `${part}:hover` : part,
  );
  const w = () => token('window-button-width');
  const h = () => token('window-button-height');
  const glyphs = () => token('window-button-glyphs');
  const plain = () => !look.has();
  const wash = () => {
    if (!plain() || !(hovered() || pressed())) return 'transparent';
    if (close) return tint('window-close');
    return `${token('window-button-icon').slice(0, 7)}${pressed() ? '33' : '1a'}`;
  };
  const sign = () => {
    const role =
      close && plain() && hovered()
        ? 'window-close-foreground'
        : 'window-button-icon';
    const ink = tint(role);
    if (glyphs() === 1)
      return hovered() || pressed() || groupHovered()
        ? glyphSvg(props.glyph(), tint(role, 0.75), w(), h(), 'small')
        : '';
    return glyphSvg(
      props.glyph(),
      ink,
      w(),
      h(),
      glyphs() === 2 ? 'classic' : 'normal',
    );
  };
  return (
    <View
      desktop={{windowControl: props.control}}
      role="button"
      accessibilityLabel={props.label()}
      tooltip={tip(props.label())}
      onLayout={e => look.measure(e.bounds.size.width, e.bounds.size.height)}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => {
        hovered.set(false);
        pressed.set(false);
      }}
      onPressDown={() => pressed.set(true)}
      onPressUp={() => pressed.set(false)}
      style={{
        width: w(),
        height: h(),
        backgroundColor: wash(),
        ...look.style(),
      }}
    >
      {look.layer()}
      <If when={sign()}>
        {src => (
          <Image
            src={src()}
            accessible={false}
            style={{
              position: 'absolute',
              left: 0,
              top: 0,
              width: w(),
              height: h(),
            }}
          />
        )}
      </If>
    </View>
  );
}

/** The skin's minimize, maximize and close buttons, in the order and
 * place its title bar asks for: minimize, maximize, close at the right;
 * close first at the left (`placement: left`); or close alone at the left
 * and the other two at the right (`split`, see [WindowButtonsSplit]). */
export function WindowButtons(props: {only?: 'close' | 'others'}) {
  const win = currentWindow();
  const maximized = () => win.state()?.mode === 'maximized';
  const left = () => token('titlebar-buttons-left') === 1;
  const order = (): WindowControl[] => {
    if (props.only === 'close') return ['close'];
    if (props.only === 'others') return ['minimize', 'maximize'];
    return left()
      ? ['close', 'minimize', 'maximize']
      : ['minimize', 'maximize', 'close'];
  };
  const glyph = (control: WindowControl): Glyph =>
    control === 'maximize' && maximized() ? 'restore' : control;
  const label = (control: WindowControl) =>
    control === 'close'
      ? tr('Close')
      : control === 'minimize'
        ? tr('Minimize')
        : maximized()
          ? tr('Restore')
          : tr('Maximize');
  return (
    <View
      onMouseEnter={() => groupHovered.set(true)}
      onMouseLeave={() => groupHovered.set(false)}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: props.only === 'others' ? 4 : left() ? 7 : 2,
      }}
    >
      <Each of={order()}>
        {control => (
          <WindowButton
            control={control()}
            glyph={() => glyph(control())}
            label={() => label(control())}
          />
        )}
      </Each>
    </View>
  );
}
