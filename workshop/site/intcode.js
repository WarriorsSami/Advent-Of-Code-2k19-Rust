// The Lab's machine: a JavaScript port of src/intcode.rs and the session hook
// in src/intcode/debug/session.rs, kept deliberately close to the Rust so the
// two can be read side by side. Supports opcodes 1–8 and 99, modes 0 and 1.
//
// Spoiler warning: `Hook.poll` below does what `Watchpoints::poll` does. If
// you're doing module 08's exercise, write the Rust one first.
(function (root) {
  'use strict';

  // OpCode → mnemonic and parameter roles (Instruction's shape).
  const OPS = {
    1: { mn: 'ADD', params: ['src', 'src', 'dst'] },
    2: { mn: 'MUL', params: ['src', 'src', 'dst'] },
    3: { mn: 'INPUT', params: ['dst'] },
    4: { mn: 'OUTPUT', params: ['src'] },
    5: { mn: 'JNZ', params: ['src', 'src'] },
    6: { mn: 'JZ', params: ['src', 'src'] },
    7: { mn: 'LT', params: ['src', 'src', 'dst'] },
    8: { mn: 'EQ', params: ['src', 'src', 'dst'] },
    99: { mn: 'HALT', params: [] },
  };

  // CpuError: `kind` matches the Rust variant name.
  class CpuError extends Error {
    constructor(kind, fields) {
      const body = Object.entries(fields || {}).map(([k, v]) => `${k}: ${v}`).join(', ');
      super(body ? `${kind} { ${body} }` : kind);
      this.kind = kind;
      this.fields = fields || {};
    }
  }

  function parse(text) {
    const parts = String(text).trim().split(',').map((s) => s.trim());
    return parts.map((s) => {
      if (!/^-?\d+$/.test(s)) throw new CpuError('Parse', { token: JSON.stringify(s) });
      return Number(s);
    });
  }

  function read(mem, addr) {
    if (addr < 0 || addr >= mem.length) throw new CpuError('OutOfBounds', { addr });
    return mem[addr];
  }

  function toAddr(v) {
    if (v < 0) throw new CpuError('NegativeAddress', { val: v });
    return v;
  }

  // Cpu::decode + Decoder. Returns the instruction, its width, and the
  // details the Lab shows (raw words, mode digits).
  function decode(mem, pc) {
    const word = read(mem, pc);
    let modes = Math.trunc(word / 100);
    const opcode = word % 100;
    const op = OPS[opcode];
    if (!op) throw new CpuError('InvalidOpcode', { op: opcode, pc });

    const operands = [];
    for (const role of op.params) {
      const mode = modes % 10;
      if (mode !== 0 && mode !== 1) throw new CpuError('InvalidMode', { mode, pc });
      const addr = pc + operands.length + 1;
      const raw = read(mem, addr);
      modes = Math.trunc(modes / 10);
      if (role === 'dst' && mode === 1) throw new CpuError('ImmediateWrite', { pc });
      operands.push(mode === 1
        ? { kind: 'imm', value: raw, role, raw, mode }
        : { kind: 'pos', addr: toAddr(raw), role, raw, mode });
    }
    if (modes !== 0) throw new CpuError('StrayModes', { pc });

    const width = 1 + operands.length;
    return { pc, word, opcode, mn: op.mn, operands, width };
  }

  function fmtOperand(o) {
    return o.kind === 'imm' ? `#${o.value}` : `[${o.addr}]`;
  }

  // Display for Instruction.
  function format(ins) {
    const [a, b, c] = ins.operands.map(fmtOperand);
    switch (ins.mn) {
      case 'ADD': case 'MUL': case 'LT': case 'EQ':
        return `${ins.mn.padEnd(4)} ${a}, ${b} -> ${c}`;
      case 'INPUT': return `INPUT -> ${a}`;
      case 'OUTPUT': return `OUTPUT <- ${a}`;
      case 'JNZ': case 'JZ': return `${ins.mn.padEnd(4)} ${a}, ${b}`;
      default: return 'HALT';
    }
  }

  // Location's Display: "0006: MUL  [13], #2 -> [13]".
  function location(ins) {
    return `${String(ins.pc).padStart(4, '0')}: ${format(ins)}`;
  }

  class Machine {
    constructor(text, input) {
      this.mem = parse(text);
      this.pc = 0;
      this.input = (input || []).slice();
    }

    load(o) {
      return o.kind === 'imm' ? o.value : read(this.mem, o.addr);
    }

    store(o, v) {
      read(this.mem, o.addr);
      this.mem[o.addr] = v;
    }

    // Cpu::execute. Returns a Status: { status, value? }.
    execute(ins) {
      const [a, b, c] = ins.operands;
      const checked = (v) => {
        if (!Number.isSafeInteger(v)) throw new CpuError('Overflow', { pc: ins.pc });
        return v;
      };
      switch (ins.mn) {
        case 'ADD': this.store(c, checked(this.load(a) + this.load(b))); break;
        case 'MUL': this.store(c, checked(this.load(a) * this.load(b))); break;
        case 'LT': this.store(c, this.load(a) < this.load(b) ? 1 : 0); break;
        case 'EQ': this.store(c, this.load(a) === this.load(b) ? 1 : 0); break;
        case 'INPUT':
          if (this.input.length === 0) return { status: 'NeedsInput' };
          this.store(a, this.input.shift());
          break;
        case 'OUTPUT': {
          const value = this.load(a);
          this.pc += ins.width;
          return { status: 'Output', value };
        }
        case 'JNZ':
          if (this.load(a) !== 0) { this.pc = toAddr(this.load(b)); return { status: 'Running' }; }
          break;
        case 'JZ':
          if (this.load(a) === 0) { this.pc = toAddr(this.load(b)); return { status: 'Running' }; }
          break;
        default:
          return { status: 'Halted' };
      }
      this.pc += ins.width;
      return { status: 'Running' };
    }

    // Cpu::step: decode, ask the hook, execute.
    step(hook) {
      const ins = decode(this.mem, this.pc);
      if (hook && hook.beforeExec(this, ins) === 'Break') return { status: 'Paused' };
      return this.execute(ins);
    }

    // Cpu::run_with, plus a step budget so a runaway loop can't freeze the page.
    runWith(input, hook, budget) {
      this.input.push(...(input || []));
      const outputs = [];
      const limit = budget || 100000;
      for (let n = 0; n < limit; n++) {
        const r = this.step(hook);
        if (r.status === 'Running') continue;
        if (r.status === 'Output') { outputs.push(r.value); continue; }
        return { outputs, status: r.status };
      }
      return { outputs, status: 'Budget' };
    }
  }

  // The session's Hook: a chain of stoppoints behind one resume guard (D4,
  // D18). Each member answers check(m, ins) with a hit or null, like
  // Stoppoint::check; the hook knows nothing else about them. `guard` can be
  // switched off to see Predict 7.1 happen.
  class Hook {
    constructor() {
      this.breaks = new Set();
      this.watches = new Map(); // address → value seen at the last check (undefined at first)
      this.singleStep = false;
      this.guard = true;
      this.resumeAt = null;
      this.last = null; // the last instruction allowed to execute
      this.pause = null;
      this.chain = [
        { label: 'breakpoint', check: (m, ins) => (this.breaks.has(ins.pc) ? true : null) },
        { label: 'watch', check: (m) => { const c = this.poll(m); return c.length ? c : null; } },
        { label: 'step', check: () => (this.singleStep ? true : null) },
      ];
    }

    poll(m) {
      const changes = [];
      for (const [addr, seen] of this.watches) {
        if (addr < 0 || addr >= m.mem.length) continue;
        const now = m.mem[addr];
        if (seen !== undefined && seen !== now) changes.push({ addr, old: seen, now });
        this.watches.set(addr, now);
      }
      return changes;
    }

    beforeExec(m, ins) {
      // Ask every member first, even when resuming (D11, D16, D17).
      const hits = [];
      for (const member of this.chain) {
        const value = member.check(m, ins);
        if (value !== null) hits.push({ label: member.label, value });
      }

      const resuming = this.resumeAt === ins.pc;
      this.resumeAt = null; // take(): consumed on every call
      if ((resuming && this.guard) || hits.length === 0) {
        this.last = ins;
        return 'Continue';
      }

      this.resumeAt = ins.pc;
      const watch = hits.find((h) => h.label === 'watch');
      this.pause = {
        at: ins,
        hits,
        changedBy: this.last,
        // Conveniences for the page; the Rust Stop offers stop.hit::<S>() instead.
        breakpoint: hits.some((h) => h.label === 'breakpoint'),
        changes: watch ? watch.value : [],
        stepOnly: hits.every((h) => h.label === 'step'),
      };
      return 'Break';
    }

    resetBaselines() {
      for (const addr of this.watches.keys()) this.watches.set(addr, undefined);
      this.resumeAt = null;
      this.last = null;
      this.pause = null;
    }
  }

  // Linear sweep (module 11): code lines and data lines for the listing.
  function sweep(mem) {
    const lines = [];
    let pc = 0;
    while (pc < mem.length) {
      try {
        const ins = decode(mem, pc);
        lines.push({ pc, kind: 'code', ins, words: mem.slice(pc, pc + ins.width) });
        pc += ins.width;
      } catch (e) {
        lines.push({ pc, kind: 'data', words: [mem[pc]] });
        pc += 1;
      }
    }
    return lines;
  }

  const api = { OPS, CpuError, parse, decode, format, location, Machine, Hook, sweep };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.Intcode = api;
})(typeof window !== 'undefined' ? window : globalThis);
