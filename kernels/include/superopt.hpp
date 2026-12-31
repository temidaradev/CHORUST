// CHRORUST superoptimizer core: shared verbatim by the SYCL GPU kernel and
// the host CPU thread pool so both paths have bit-identical semantics and
// enumerate the exact same canonical candidate set.
//
// Machine: 4 x 64-bit registers. r0 = x, r1 = y (0 for arity=1), r2 = r3 = 0.
// Result is r0 after the last instruction (whose dst is fixed to r0).
#pragma once

#include <algorithm>
#include <cstdint>
#include <vector>

#include "chrorust.h"

namespace so {

enum Op : uint8_t {
  ADD = 0,
  SUB = 1,
  AND = 2,
  OR = 3,
  XOR = 4,
  IMUL = 5,
  LEA2 = 6,
  LEA4 = 7,
  LEA8 = 8,
  SHL = 9,
  SHR = 10,
  SAR = 11,
  MULHU = 12,
  MULHS = 13,
  SLT = 14,
  SLTU = 15,
  CMOVNZ = 16,  // dst = (a != 0) ? B : dst  (reads dst, a, and B if reg)
  NEG = 17,     // unary (b == 0): -a
  NOT = 18,     // unary (b == 0): ~a
  SETZ = 19,    // unary (b == 0): (a == 0) ? 1 : 0
  N_OPS = 20
};

static constexpr uint32_t NREG = 4;
static constexpr uint32_t NB = 9;  // 0..3 = r0..r3, 4..8 = 5 immediates (or 0..8 = 9 shifts)
static constexpr uint32_t DIGITS = static_cast<uint32_t>(N_OPS) * NREG * NREG * NB;  // 2880 < 4096

struct alignas(4) PackedInst {
  uint8_t op;
  uint8_t dst;
  uint8_t a;
  uint8_t b;
};

struct alignas(8) InstPair {
  PackedInst i0;
  PackedInst i1;
};

struct alignas(8) S0Group {
  PackedInst s0;
  uint32_t s1_start;
  uint32_t s1_count;
};

// Scalar 4-register state (avoids local-memory spills on GPUs from dynamic array indexing).
struct Regs {
  uint64_t r0, r1, r2, r3;
};

inline bool is_unary(uint32_t op) { return op >= NEG; }
inline bool is_shift(uint32_t op) { return op >= SHL && op <= SAR; }
inline bool is_comm(uint32_t op) {
  return op == ADD || op == AND || op == OR || op == XOR || op == IMUL || op == MULHU || op == MULHS;
}

inline uint32_t encode_digit(PackedInst i) {
  return ((static_cast<uint32_t>(i.op) * NREG + i.dst) * NREG + i.a) * NB + i.b;
}

inline PackedInst decode_digit(uint32_t d) {
  PackedInst i;
  i.b = static_cast<uint8_t>(d % NB);
  d /= NB;
  i.a = static_cast<uint8_t>(d % NREG);
  d /= NREG;
  i.dst = static_cast<uint8_t>(d % NREG);
  d /= NREG;
  i.op = static_cast<uint8_t>(d);
  return i;
}

inline uint64_t pack_cand(const PackedInst *p, uint32_t len) {
  uint64_t c = 0;
  for (uint32_t k = 0; k < len; ++k) {
    c |= static_cast<uint64_t>(encode_digit(p[k])) << (12u * k);
  }
  return c;
}

inline void unpack_cand(uint64_t cand, uint32_t len, PackedInst *out) {
  for (uint32_t k = 0; k < len; ++k) {
    out[k] = decode_digit(static_cast<uint32_t>((cand >> (12u * k)) & 0xFFFu));
  }
}

inline uint64_t mulhu(uint64_t a, uint64_t b) {
#if defined(__SIZEOF_INT128__)
  return static_cast<uint64_t>((static_cast<unsigned __int128>(a) * static_cast<unsigned __int128>(b)) >> 64);
#else
  uint64_t al = a & 0xffffffffu, ah = a >> 32, bl = b & 0xffffffffu, bh = b >> 32;
  uint64_t ll = al * bl, lh = al * bh, hl = ah * bl, hh = ah * bh;
  uint64_t mid = (ll >> 32) + (lh & 0xffffffffu) + (hl & 0xffffffffu);
  return hh + (lh >> 32) + (hl >> 32) + (mid >> 32);
#endif
}

inline uint64_t mulhs(uint64_t a, uint64_t b) {
#if defined(__SIZEOF_INT128__)
  return static_cast<uint64_t>((static_cast<__int128>(static_cast<int64_t>(a)) *
                                static_cast<__int128>(static_cast<int64_t>(b))) >>
                               64);
#else
  uint64_t h = mulhu(a, b);
  if (static_cast<int64_t>(a) < 0) h -= b;
  if (static_cast<int64_t>(b) < 0) h -= a;
  return h;
#endif
}

// Branchless / register-only register and immediate accessors (zero local memory spills on GPU).
inline uint64_t get_reg(const Regs &r, uint8_t idx) {
  return (idx == 0) ? r.r0 : (idx == 1) ? r.r1 : (idx == 2) ? r.r2 : r.r3;
}

inline void set_reg(Regs &r, uint8_t idx, uint64_t v) {
  if (idx == 0) r.r0 = v;
  else if (idx == 1) r.r1 = v;
  else if (idx == 2) r.r2 = v;
  else r.r3 = v;
}

inline uint64_t get_imm(const CrImmConfig &cfg, uint8_t idx) {
  switch (idx) {
    case 0: return static_cast<uint64_t>(cfg.imm[0]);
    case 1: return static_cast<uint64_t>(cfg.imm[1]);
    case 2: return static_cast<uint64_t>(cfg.imm[2]);
    case 3: return static_cast<uint64_t>(cfg.imm[3]);
    default: return static_cast<uint64_t>(cfg.imm[4]);
  }
}

inline uint32_t get_shift(const CrImmConfig &cfg, uint8_t idx) {
  switch (idx) {
    case 0: return cfg.shift[0] & 63u;
    case 1: return cfg.shift[1] & 63u;
    case 2: return cfg.shift[2] & 63u;
    case 3: return cfg.shift[3] & 63u;
    case 4: return cfg.shift[4] & 63u;
    case 5: return cfg.shift[5] & 63u;
    case 6: return cfg.shift[6] & 63u;
    case 7: return cfg.shift[7] & 63u;
    default: return cfg.shift[8] & 63u;
  }
}

// Evaluate one instruction and return its result value (does not write back).
inline uint64_t eval_inst(PackedInst i, const CrImmConfig &cfg, const Regs &r) {
  const uint64_t a = get_reg(r, i.a);
  switch (i.op) {
    case ADD: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return a + b;
    }
    case SUB: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return a - b;
    }
    case AND: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return a & b;
    }
    case OR: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return a | b;
    }
    case XOR: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return a ^ b;
    }
    case IMUL: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return a * b;
    }
    case LEA2: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return a + (b << 1);
    }
    case LEA4: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return a + (b << 2);
    }
    case LEA8: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return a + (b << 3);
    }
    case SHL: return a << get_shift(cfg, i.b);
    case SHR: return a >> get_shift(cfg, i.b);
    case SAR: return static_cast<uint64_t>(static_cast<int64_t>(a) >> get_shift(cfg, i.b));
    case MULHU: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return mulhu(a, b);
    }
    case MULHS: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return mulhs(a, b);
    }
    case SLT: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return static_cast<int64_t>(a) < static_cast<int64_t>(b) ? 1ull : 0ull;
    }
    case SLTU: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return a < b ? 1ull : 0ull;
    }
    case CMOVNZ: {
      const uint64_t b = (i.b < NREG) ? get_reg(r, i.b) : get_imm(cfg, i.b - NREG);
      return (a != 0) ? b : get_reg(r, i.dst);
    }
    case NEG: return 0ull - a;
    case NOT: return ~a;
    default: return (a == 0) ? 1ull : 0ull;  // SETZ
  }
}

inline void step(PackedInst i, const CrImmConfig &cfg, Regs &r) {
  set_reg(r, i.dst, eval_inst(i, cfg, r));
}

inline uint64_t run(const PackedInst *p, uint32_t len, const CrImmConfig &cfg, uint64_t x, uint64_t y) {
  Regs r{x, y, 0, 0};
  for (uint32_t k = 0; k < len; ++k) step(p[k], cfg, r);
  return r.r0;
}

// Register masks for static dataflow/canonical pruning.
inline uint32_t inst_reads(PackedInst i) {
  uint32_t m = 1u << i.a;
  if (!is_unary(i.op) && !is_shift(i.op) && i.b < NREG) m |= (1u << i.b);
  if (i.op == CMOVNZ) m |= (1u << i.dst);
  return m;
}

inline uint32_t inst_kills(PackedInst i) {
  return i.op == CMOVNZ ? 0u : (1u << i.dst);
}

inline uint32_t lowest_unwritten(uint32_t written) {
  for (uint32_t r = 0; r < NREG; ++r)
    if (!(written & (1u << r))) return r;
  return NREG;
}

// Canonical validity of one instruction given the bitmask of defined registers.
inline bool inst_valid(PackedInst i, uint32_t written, bool is_last, const CrImmConfig &cfg) {
  if (i.op >= N_OPS || i.dst >= NREG || i.a >= NREG || i.b >= NB) return false;
  if (is_last && i.dst != 0) return false;
  if (is_unary(i.op) && i.b != 0) return false;
  if (is_comm(i.op) && i.b < NREG && i.a > i.b) return false;

  // Read-before-write check.
  if (!(written & (1u << i.a))) return false;
  if (!is_unary(i.op) && !is_shift(i.op) && i.b < NREG && !(written & (1u << i.b))) return false;
  if (i.op == CMOVNZ && !(written & (1u << i.dst))) return false;

  // Canonical temp allocation: writing a fresh register must pick the lowest unwritten one.
  if (!(written & (1u << i.dst)) && i.dst != lowest_unwritten(written)) return false;

  // Soundness-preserving trivial no-op / redundant identity elimination.
  if ((i.op == AND || i.op == OR) && i.b == i.a && i.dst == i.a) return false;
  if ((i.op == SUB || i.op == SLT || i.op == SLTU) && i.b == i.a) return false;
  if (i.op == XOR && i.b == i.a && i.a != 0) return false;  // XOR r, r0, r0 is the canonical zero
  if (i.op == CMOVNZ && i.b == i.dst) return false;
  if (i.op == IMUL && i.b >= NREG && cfg.imm[i.b - NREG] == 1 && i.dst == i.a) return false;
  if ((i.op == ADD || i.op == SUB || i.op == OR || i.op == XOR) &&
      i.b >= NREG && cfg.imm[i.b - NREG] == 0 && i.dst == i.a)
    return false;

  return true;
}

}  // namespace so

// Host-side canonical bucket/prefix/suffix plan builder shared by GPU and CPU.
namespace so::host {

struct Bucket {
  uint32_t written_after_prefix;
  uint32_t must_read;
  // For L=3: p0 in i0, i1 unused. For L=4: (p0, p1) in (i0, i1).
  std::vector<InstPair> prefixes;
  // Suffixes factored by s0: each S0Group owns a contiguous slice of `s1s`
  // sorted by `s1.op` so each thread executes s0 ONCE and loops over all s1s in registers!
  std::vector<S0Group> s0_groups;
  std::vector<PackedInst> s1s;
};

struct SearchPlan {
  uint32_t len;
  uint32_t arity;
  std::vector<PackedInst> l1_cands;
  std::vector<InstPair> l2_cands;
  std::vector<Bucket> buckets;
  uint64_t total_candidates = 0;
};

inline std::vector<PackedInst> enum_valid(uint32_t written, bool is_last, const CrImmConfig &cfg) {
  std::vector<PackedInst> out;
  for (uint32_t op = 0; op < N_OPS; ++op) {
    uint32_t d_end = is_last ? 1u : NREG;
    for (uint32_t dst = 0; dst < d_end; ++dst) {
      for (uint32_t a = 0; a < NREG; ++a) {
        uint32_t b_end = is_unary(op) ? 1u : NB;
        for (uint32_t b = 0; b < b_end; ++b) {
          PackedInst inst{static_cast<uint8_t>(op), static_cast<uint8_t>(dst),
                          static_cast<uint8_t>(a), static_cast<uint8_t>(b)};
          if (inst_valid(inst, written, is_last, cfg)) out.push_back(inst);
        }
      }
    }
  }
  return out;
}

inline SearchPlan build_plan(uint32_t len, uint32_t arity, const CrImmConfig &cfg) {
  SearchPlan plan{};
  plan.len = len;
  plan.arity = arity;
  const uint32_t init_written = (arity == 1) ? 0x1u : 0x3u;

  if (len == 1) {
    plan.l1_cands = enum_valid(init_written, true, cfg);
    plan.total_candidates = plan.l1_cands.size();
    return plan;
  }

  std::vector<PackedInst> mid_by_w[16], last_by_w[16];
  for (uint32_t w = 1; w < 16; ++w) {
    mid_by_w[w] = enum_valid(w, false, cfg);
    last_by_w[w] = enum_valid(w, true, cfg);
  }

  if (len == 2) {
    for (const PackedInst &p0 : mid_by_w[init_written]) {
      const uint32_t w1 = init_written | (1u << p0.dst);
      const uint32_t req = 1u << p0.dst;
      for (const PackedInst &p1 : last_by_w[w1]) {
        if ((inst_reads(p1) & req) != req) continue;
        plan.l2_cands.push_back(InstPair{p0, p1});
      }
    }
    plan.total_candidates = plan.l2_cands.size();
    return plan;
  }

  int bucket_idx[256];
  for (int &x : bucket_idx) x = -1;

  auto get_bucket = [&](uint32_t w, uint32_t mr) -> Bucket & {
    uint32_t key = (w << 4) | mr;
    if (bucket_idx[key] < 0) {
      bucket_idx[key] = static_cast<int>(plan.buckets.size());
      plan.buckets.push_back(Bucket{w, mr, {}, {}, {}});
    }
    return plan.buckets[static_cast<size_t>(bucket_idx[key])];
  };

  if (len == 3) {
    for (const PackedInst &p0 : mid_by_w[init_written]) {
      const uint32_t w1 = init_written | (1u << p0.dst);
      const uint32_t mr = 1u << p0.dst;
      get_bucket(w1, mr).prefixes.push_back(InstPair{p0, PackedInst{0, 0, 0, 0}});
    }
  } else {
    for (const PackedInst &p0 : mid_by_w[init_written]) {
      const uint32_t w1 = init_written | (1u << p0.dst);
      const uint32_t p0_bit = 1u << p0.dst;
      for (const PackedInst &p1 : mid_by_w[w1]) {
        const bool p0_read_by_p1 = (inst_reads(p1) & p0_bit) != 0;
        const bool p0_killed_by_p1 = (inst_kills(p1) & p0_bit) != 0;
        if (!p0_read_by_p1 && p0_killed_by_p1) continue;
        const uint32_t w2 = w1 | (1u << p1.dst);
        uint32_t mr = 1u << p1.dst;
        if (!p0_read_by_p1) mr |= p0_bit;
        get_bucket(w2, mr).prefixes.push_back(InstPair{p0, p1});
      }
    }
  }

  // Factor suffixes by s0 into S0Groups (each owning a slice of valid live s1s).
  for (Bucket &b : plan.buckets) {
    const uint32_t w = b.written_after_prefix;
    const uint32_t mr = b.must_read;
    for (const PackedInst &s0 : mid_by_w[w]) {
      const uint32_t w_next = w | (1u << s0.dst);
      const uint32_t s0_bit = 1u << s0.dst;
      const uint32_t s0_reads = inst_reads(s0);
      const uint32_t s0_kills = inst_kills(s0);
      const uint32_t start = static_cast<uint32_t>(b.s1s.size());
      for (const PackedInst &s1 : last_by_w[w_next]) {
        const uint32_t s1_reads = inst_reads(s1);
        if (!(s1_reads & s0_bit)) continue;
        const uint32_t live_in = (s1_reads & ~s0_kills) | s0_reads;
        if ((live_in & mr) != mr) continue;
        b.s1s.push_back(s1);
      }
      const uint32_t count = static_cast<uint32_t>(b.s1s.size()) - start;
      if (count > 0) {
        b.s0_groups.push_back(S0Group{s0, start, count});
      }
    }
    plan.total_candidates += static_cast<uint64_t>(b.prefixes.size()) * b.s1s.size();
  }

  return plan;
}

}  // namespace so::host
