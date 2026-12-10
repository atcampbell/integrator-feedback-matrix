// A rotary knob drawn in SVG, controlling a hidden 0–1 range input.
//
// The input stays the source of truth: the knob writes to it and fires its
// `input` event, and redraws whenever that event fires, so code that sets the
// input directly (e.g. randomising) moves the knob too.
//
// Two variants:
// - unipolar: the filled arc runs from the start of the sweep (bottom left)
//   to the value.
// - bipolar: for parameters that run from -1 to 1. A marker sits at the top
//   centre (0.5, which Rust maps to 0) and the filled arc runs from there to
//   the value, in either direction.
//
// Interaction: drag up/down (hold shift for fine control), scroll, or use the
// arrow keys when focused. Double-click resets to the default value.

const SIZE = 48;
const CENTRE = SIZE / 2;
const RADIUS = 18;
// The arc runs from 150° anticlockwise of the top to 150° clockwise of it,
// leaving a gap at the bottom.
const SWEEP = 150;
// Pixels of vertical drag for the full 0–1 range.
const DRAG_RANGE = 200;
const FINE_FACTOR = 0.1;
const KEY_STEP = 0.01;
const WHEEL_STEP = 0.01;

const SVG_NS = 'http://www.w3.org/2000/svg';

const clamp01 = (value) => Math.min(1, Math.max(0, value));

// Angle in degrees, clockwise from the top, for a 0–1 value.
const angle_for = (value) => -SWEEP + value * 2 * SWEEP;

// A point on a circle of `radius` at `angle` degrees clockwise from the top.
const point = (angle, radius) => {
    const radians = (angle * Math.PI) / 180;
    return [CENTRE + radius * Math.sin(radians), CENTRE - radius * Math.cos(radians)];
};

// SVG path for an arc between two angles, drawn clockwise from the smaller.
const arc_path = (from, to) => {
    const start = Math.min(from, to);
    const end = Math.max(from, to);
    const [x1, y1] = point(start, RADIUS);
    const [x2, y2] = point(end, RADIUS);
    const large_arc = end - start > 180 ? 1 : 0;
    return `M ${x1} ${y1} A ${RADIUS} ${RADIUS} 0 ${large_arc} 1 ${x2} ${y2}`;
};

const svg_element = (name, attributes) => {
    const element = document.createElementNS(SVG_NS, name);
    for (const [key, value] of Object.entries(attributes)) {
        element.setAttribute(key, value);
    }
    return element;
};

// Replace `input` (a 0–1 range input) with a knob. `label` is read out by
// screen readers. Returns the knob's SVG element, already inserted after the
// input.
export function createKnob(input, { bipolar = false, label = '' } = {}) {
    const default_value = parseFloat(input.value);
    input.hidden = true;

    const svg = svg_element('svg', {
        class: 'knob',
        width: SIZE,
        height: SIZE,
        viewBox: `0 0 ${SIZE} ${SIZE}`,
        tabindex: 0,
        role: 'slider',
        'aria-label': label,
        'aria-valuemin': 0,
        'aria-valuemax': 1,
    });

    const track = svg_element('path', { class: 'knob-track', d: arc_path(-SWEEP, SWEEP) });
    const fill = svg_element('path', { class: 'knob-fill' });
    const needle = svg_element('line', { class: 'knob-needle', x1: CENTRE, y1: CENTRE });
    svg.append(track, fill);

    if (bipolar) {
        // A short tick just outside the arc at the top: the zero point.
        const [x1, y1] = point(0, RADIUS + 2);
        const [x2, y2] = point(0, RADIUS + 5);
        svg.append(svg_element('line', { class: 'knob-centre', x1, y1, x2, y2 }));
    }
    svg.append(needle);

    const draw = () => {
        const value = clamp01(parseFloat(input.value));
        const angle = angle_for(value);
        const fill_from = bipolar ? 0 : -SWEEP;
        fill.setAttribute('d', angle === fill_from ? '' : arc_path(fill_from, angle));
        const [x, y] = point(angle, RADIUS);
        needle.setAttribute('x2', x);
        needle.setAttribute('y2', y);
        svg.setAttribute('aria-valuenow', value);
    };

    // Set a new value and let the rest of the page know, exactly as if the
    // range input itself had been moved.
    const set_value = (value) => {
        input.value = clamp01(value);
        input.dispatchEvent(new Event('input'));
    };

    input.addEventListener('input', draw);

    // Dragging. The move and end listeners go on the window for the length of
    // the drag only, so the drag follows the pointer anywhere and a release
    // anywhere ends it. If a release is still missed (e.g. it happened outside
    // the browser window), the next move arrives with no buttons held and ends
    // the drag then, rather than letting hovering keep turning the knob.
    let drag = null;

    const on_drag_move = (event) => {
        if (drag == null || event.pointerId !== drag.pointer_id) {
            return;
        }
        if (event.buttons === 0) {
            end_drag();
            return;
        }
        const scale = event.shiftKey ? FINE_FACTOR : 1;
        set_value(drag.value + ((drag.y - event.clientY) / DRAG_RANGE) * scale);
    };

    const end_drag = () => {
        drag = null;
        window.removeEventListener('pointermove', on_drag_move);
        window.removeEventListener('pointerup', end_drag);
        window.removeEventListener('pointercancel', end_drag);
        window.removeEventListener('blur', end_drag);
    };

    svg.addEventListener('pointerdown', (event) => {
        // Only the main button (left mouse, a touch or a pen) turns the knob.
        if (event.button !== 0) {
            return;
        }
        // Stop the drag selecting text on the page.
        event.preventDefault();
        end_drag();
        drag = { pointer_id: event.pointerId, y: event.clientY, value: parseFloat(input.value) };
        svg.setPointerCapture(event.pointerId);
        window.addEventListener('pointermove', on_drag_move);
        window.addEventListener('pointerup', end_drag);
        window.addEventListener('pointercancel', end_drag);
        // Switching away from the window mid-drag ends it.
        window.addEventListener('blur', end_drag);
        svg.focus();
    });

    svg.addEventListener('dblclick', () => set_value(default_value));

    // `passive: false` so the page doesn't scroll while turning the knob.
    svg.addEventListener(
        'wheel',
        (event) => {
            event.preventDefault();
            const scale = event.shiftKey ? FINE_FACTOR : 1;
            set_value(parseFloat(input.value) - Math.sign(event.deltaY) * WHEEL_STEP * scale);
        },
        { passive: false },
    );

    svg.addEventListener('keydown', (event) => {
        const direction = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 }[event.key];
        if (direction == null) {
            return;
        }
        event.preventDefault();
        const scale = event.shiftKey ? FINE_FACTOR : 1;
        set_value(parseFloat(input.value) + direction * KEY_STEP * scale);
    });

    input.after(svg);
    draw();
    return svg;
}
