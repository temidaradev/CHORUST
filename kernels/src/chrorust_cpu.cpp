// Host CPU superoptimizer engine + evaluation/formatting entrypoints.
// Uses the exact same canonical bucket/S0Group plan and `so::step` /
// `so::eval_inst` / `so::run` as the SYCL GPU engine for bit-identical results.

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <thread>
#include <vector>

#include "chrorust.h"
#include "superopt.hpp"

namespace {
using Clock = std::chrono::steady_clock;
double ms_since(Clock::time_point t0) {
  return std::chrono::duration<double, std::milli>(Clock::now() - t0).count();
}

constexpr uint32_t kFastVecs = 4;
}  // namespace

extern "C" int chrorust_search_cpu(const CrSearchParams *params,
                                   const uint64_t *xs, const uint64_t *ys, const uint64_t *want,
                                   uint64_t *hits, CrSearchStats *stats, uint32_t threads) {
  if (!params || !xs || !ys || !want || !stats) return CR_ERR_BAD_ARGS;
  if (params->len < 1 || params->len > CR_MAX_LEN || (params->arity != 1 && params->arity != 2) ||
      params->n_vecs == 0 || params->n_vecs > CR_MAX_VECS) {
    return CR_ERR_BAD_ARGS;
  }

  const auto t_total = Clock::now();
  const uint32_t len = params->len;
  const uint32_t n = params->n_vecs;
  const uint32_t max_hits = params->max_hits;
  const CrImmConfig cfg = params->imms;
  const uint32_t n_fast = std::min(n, kFastVecs);

  const so::host::SearchPlan plan = so::host::build_plan(len, params->arity, cfg);

  const auto t_kern = Clock::now();
  std::atomic<uint64_t> count{0};
  if (threads == 0) threads = std::max(1u, std::thread::hardware_concurrency());

  auto record_hit = [&](uint64_t cand) {
    uint64_t k = count.fetch_add(1, std::memory_order_relaxed);
    if (hits && k < max_hits) hits[k] = cand;
  };

  if (len == 1) {
    for (const so::PackedInst &p0 : plan.l1_cands) {
      bool ok = true;
      for (uint32_t v = 0; v < n; ++v) {
        if (so::run(&p0, 1, cfg, xs[v], ys[v]) != want[v]) {
          ok = false;
          break;
        }
      }
      if (ok) record_hit(so::pack_cand(&p0, 1));
    }
  } else if (len == 2) {
    const size_t total = plan.l2_cands.size();
    std::atomic<size_t> next{0};
    constexpr size_t kChunk = 2048;
    const uint32_t nt = std::min<uint32_t>(threads, std::max<uint32_t>(1, static_cast<uint32_t>(total / kChunk)));
    auto worker = [&] {
      for (;;) {
        size_t s = next.fetch_add(kChunk, std::memory_order_relaxed);
        if (s >= total) return;
        size_t e = std::min(total, s + kChunk);
        for (size_t idx = s; idx < e; ++idx) {
          so::PackedInst p[2] = {plan.l2_cands[idx].i0, plan.l2_cands[idx].i1};
          bool ok = true;
          for (uint32_t v = 0; v < n; ++v) {
            if (so::run(p, 2, cfg, xs[v], ys[v]) != want[v]) {
              ok = false;
              break;
            }
          }
          if (ok) record_hit(so::pack_cand(p, 2));
        }
      }
    };
    if (nt <= 1) {
      worker();
    } else {
      std::vector<std::thread> pool;
      for (uint32_t i = 1; i < nt; ++i) pool.emplace_back(worker);
      worker();
      for (auto &th : pool) th.join();
    }
  } else {
    // L=3 or L=4: pre-evaluate prefix states, factor by s0, evaluate s1s in registers.
    const uint64_t want0 = want[0];
    for (const so::host::Bucket &b : plan.buckets) {
      const size_t P = b.prefixes.size();
      const size_t G = b.s0_groups.size();
      if (P == 0 || G == 0) continue;

      std::vector<uint64_t> pre(static_cast<size_t>(n_fast) * 4 * P);
      for (size_t pi = 0; pi < P; ++pi) {
        for (uint32_t v = 0; v < n_fast; ++v) {
          so::Regs r{xs[v], ys[v], 0, 0};
          so::step(b.prefixes[pi].i0, cfg, r);
          if (len == 4) so::step(b.prefixes[pi].i1, cfg, r);
          pre[(static_cast<size_t>(v) * 4 + 0) * P + pi] = r.r0;
          pre[(static_cast<size_t>(v) * 4 + 1) * P + pi] = r.r1;
          pre[(static_cast<size_t>(v) * 4 + 2) * P + pi] = r.r2;
          pre[(static_cast<size_t>(v) * 4 + 3) * P + pi] = r.r3;
        }
      }

      const uint64_t *r0_v0 = pre.data() + 0 * P;
      const uint64_t *r1_v0 = pre.data() + 1 * P;
      const uint64_t *r2_v0 = pre.data() + 2 * P;
      const uint64_t *r3_v0 = pre.data() + 3 * P;

      std::atomic<size_t> next_g{0};
      auto worker = [&] {
        for (;;) {
          size_t gi = next_g.fetch_add(1, std::memory_order_relaxed);
          if (gi >= G) return;
          const so::S0Group grp = b.s0_groups[gi];
          const uint32_t s1_end = grp.s1_start + grp.s1_count;
          for (size_t pi = 0; pi < P; ++pi) {
            so::Regs m0{r0_v0[pi], r1_v0[pi], r2_v0[pi], r3_v0[pi]};
            so::step(grp.s0, cfg, m0);
            for (uint32_t k = grp.s1_start; k < s1_end; ++k) {
              const so::PackedInst s1 = b.s1s[k];
              if (so::eval_inst(s1, cfg, m0) != want0) continue;

              bool ok = true;
              for (uint32_t v = 1; v < n_fast; ++v) {
                so::Regs mv{
                    pre[(static_cast<size_t>(v) * 4 + 0) * P + pi],
                    pre[(static_cast<size_t>(v) * 4 + 1) * P + pi],
                    pre[(static_cast<size_t>(v) * 4 + 2) * P + pi],
                    pre[(static_cast<size_t>(v) * 4 + 3) * P + pi],
                };
                so::step(grp.s0, cfg, mv);
                if (so::eval_inst(s1, cfg, mv) != want[v]) {
                  ok = false;
                  break;
                }
              }
              if (!ok) continue;

              so::PackedInst full[4];
              if (len == 3) {
                full[0] = b.prefixes[pi].i0;
                full[1] = grp.s0;
                full[2] = s1;
              } else {
                full[0] = b.prefixes[pi].i0;
                full[1] = b.prefixes[pi].i1;
                full[2] = grp.s0;
                full[3] = s1;
              }
              for (uint32_t v = n_fast; v < n; ++v) {
                if (so::run(full, len, cfg, xs[v], ys[v]) != want[v]) {
                  ok = false;
                  break;
                }
              }
              if (ok) record_hit(so::pack_cand(full, len));
            }
          }
        }
      };

      if (threads <= 1) {
        worker();
      } else {
        std::vector<std::thread> pool;
        pool.reserve(threads - 1);
        for (uint32_t i = 1; i < threads; ++i) pool.emplace_back(worker);
        worker();
        for (auto &th : pool) th.join();
      }
    }
  }

  const double kern_ms = ms_since(t_kern);
  const uint64_t n_hits = count.load(std::memory_order_relaxed);
  if (hits && n_hits > 0) {
    const size_t stored = static_cast<size_t>(std::min<uint64_t>(n_hits, max_hits));
    std::sort(hits, hits + stored);
  }

  stats->n_hits = n_hits;
  stats->tested = plan.total_candidates;
  stats->kernel_ms = kern_ms;
  stats->total_ms = ms_since(t_total);
  return CR_OK;
}

extern "C" uint64_t chrorust_run(uint64_t cand, uint32_t len, const CrImmConfig *imms, uint64_t x, uint64_t y) {
  if (!imms || len < 1 || len > CR_MAX_LEN) return 0;
  so::PackedInst p[4];
  so::unpack_cand(cand, len, p);
  return so::run(p, len, *imms, x, y);
}

extern "C" uint64_t chrorust_filter_batch(uint64_t cand, uint32_t len, const CrImmConfig *imms,
                                          const uint64_t *xs, const uint64_t *ys, const uint64_t *want,
                                          uint64_t n_vecs, uint64_t *first_fail_idx) {
  if (!imms || !xs || !ys || !want || len < 1 || len > CR_MAX_LEN) {
    if (first_fail_idx) *first_fail_idx = 0;
    return 0;
  }
  so::PackedInst p[4];
  so::unpack_cand(cand, len, p);
  const CrImmConfig cfg = *imms;
  for (uint64_t v = 0; v < n_vecs; ++v) {
    if (so::run(p, len, cfg, xs[v], ys[v]) != want[v]) {
      if (first_fail_idx) *first_fail_idx = v;
      return v;
    }
  }
  if (first_fail_idx) *first_fail_idx = n_vecs;
  return n_vecs;
}

extern "C" void chrorust_format(uint64_t cand, uint32_t len, const CrImmConfig *imms, char *buf, size_t buf_len) {
  if (!buf || buf_len == 0) return;
  buf[0] = '\0';
  if (!imms || len < 1 || len > CR_MAX_LEN) return;
  static const char *names[so::N_OPS] = {
      "add", "sub", "and", "or", "xor", "imul",
      "lea2", "lea4", "lea8",
      "shl", "shr", "sar",
      "mulhu", "mulhs",
      "slt", "sltu",
      "cmovnz",
      "neg", "not", "setz",
  };
  so::PackedInst p[4];
  so::unpack_cand(cand, len, p);
  size_t off = 0;
  for (uint32_t k = 0; k < len && off + 1 < buf_len; ++k) {
    const so::PackedInst &i = p[k];
    const char *op_name = (i.op < so::N_OPS) ? names[i.op] : "???";
    char b[48];
    if (so::is_unary(i.op)) {
      b[0] = '\0';
    } else if (so::is_shift(i.op)) {
      std::snprintf(b, sizeof b, ", %u", imms->shift[i.b]);
    } else if (i.b < so::NREG) {
      std::snprintf(b, sizeof b, ", r%u", i.b);
    } else {
      std::snprintf(b, sizeof b, ", %lld", static_cast<long long>(imms->imm[i.b - so::NREG]));
    }
    int w = std::snprintf(buf + off, buf_len - off, "%s%s r%u, r%u%s",
                          k ? "; " : "", op_name, i.dst, i.a, b);
    if (w < 0) break;
    off += static_cast<size_t>(w);
  }
}
