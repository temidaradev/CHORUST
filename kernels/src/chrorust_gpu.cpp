// SYCL 2020 GPU superoptimizer engine (AdaptiveCpp).
//
// Portable across CUDA (sm_61) and generic SSCP (Level Zero / Intel Arc):
// no CUDA-only APIs, no PTX asm, no warp-size assumptions.
//
// Key GPU optimizations:
//  1. Exact canonical + dead-write-pruned instruction buckets built once on host.
//  2. Zero local-memory spills: scalar register file `so::Regs` + scalar imm/shift lookup.
//  3. Suffix factoring by s0: each work-item loads prefix state ONCE, runs s0 ONCE,
//     and loops over all ~50-250 live s1 instructions in registers (1 ALU op/candidate,
//     >50x global memory bandwidth reduction).
//  4. Flat 1D launch over (s0_group, pi) with Pc padded to 128: every adjacent work-item
//     in a subgroup executes the EXACT SAME (s0, s1) instruction stream with 100% coalesced
//     SoA loads of prefix register states and zero switch-case divergence.
//  5. Persistent grow-only device arenas + intentionally leaked SYCL context.

#include <sycl/sycl.hpp>

#include <algorithm>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <mutex>
#include <optional>
#include <stdexcept>
#include <string>

#include "chrorust.h"
#include "superopt.hpp"

namespace {

struct DeviceArena {
  void *ptr = nullptr;
  size_t size = 0;
};

struct Context {
  std::optional<sycl::queue> q;
  DeviceArena vecs;       // 3 * 64 * u64
  DeviceArena hits;       // max_hits * u64
  DeviceArena count;      // 1 * ull
  DeviceArena prefixes;   // InstPair[P_chunk]
  DeviceArena s0_groups;  // S0Group[G]
  DeviceArena s1s;        // PackedInst[S1]
  DeviceArena pre_state;  // u64[4 * 4 * P_chunk]
  std::string last_error;
};

// Intentionally leaked: destroying the queue from a static destructor runs
// after the CUDA runtime has unloaded (cudaErrorCudartUnloading).
Context &ctx() {
  static Context *c = new Context;
  return *c;
}

std::mutex &ctx_mutex() {
  static std::mutex m;
  return m;
}

using Clock = std::chrono::steady_clock;
double ms_since(Clock::time_point t0) {
  return std::chrono::duration<double, std::milli>(Clock::now() - t0).count();
}

void ensure(sycl::queue &q, DeviceArena &a, size_t need) {
  if (need == 0) need = 8;
  if (a.size >= need) return;
  if (a.ptr) sycl::free(a.ptr, q);
  size_t cap = need + need / 4;
  a.ptr = sycl::malloc_device(cap, q);
  if (!a.ptr) throw std::runtime_error("sycl::malloc_device failed");
  a.size = cap;
}

int init_locked(char *name, size_t name_len) {
  Context &c = ctx();
  if (!c.q) {
    try {
      c.q.emplace(sycl::gpu_selector_v, sycl::property::queue::in_order{});
    } catch (const sycl::exception &e) {
      c.last_error = e.what();
      return CR_ERR_NO_DEVICE;
    }
  }
  if (name && name_len) {
    auto d = c.q->get_device();
    std::snprintf(name, name_len, "%s [%s]", d.get_info<sycl::info::device::name>().c_str(),
                  d.get_platform().get_info<sycl::info::platform::name>().c_str());
  }
  return CR_OK;
}

constexpr uint32_t kFastVecs = 4;
constexpr size_t kMaxPChunk = 32768;
constexpr size_t kPadAlign = 128;
// Cap work-items per kernel launch so each launch tests ~500M-1B candidates smoothly.
constexpr uint64_t kMaxLaunchThreads = 8ull * 1024ull * 1024ull;

}  // namespace

extern "C" int chrorust_gpu_init(char *name, size_t name_len) {
  std::lock_guard<std::mutex> lock(ctx_mutex());
  return init_locked(name, name_len);
}

extern "C" const char *chrorust_last_error(void) { return ctx().last_error.c_str(); }

extern "C" int chrorust_search_gpu(const CrSearchParams *params,
                                   const uint64_t *xs, const uint64_t *ys, const uint64_t *want,
                                   uint64_t *hits, CrSearchStats *stats) {
  std::lock_guard<std::mutex> lock(ctx_mutex());
  if (!params || !xs || !ys || !want || !stats) return CR_ERR_BAD_ARGS;
  if (params->len < 1 || params->len > CR_MAX_LEN || (params->arity != 1 && params->arity != 2) ||
      params->n_vecs == 0 || params->n_vecs > CR_MAX_VECS) {
    return CR_ERR_BAD_ARGS;
  }
  if (int rc = init_locked(nullptr, 0); rc != CR_OK) return rc;

  const auto t_total = Clock::now();
  const uint32_t len = params->len;
  const uint32_t n = params->n_vecs;
  const uint32_t max_hits = params->max_hits;
  const CrImmConfig cfg = params->imms;
  const uint32_t n_fast = std::min(n, kFastVecs);

  const so::host::SearchPlan plan = so::host::build_plan(len, params->arity, cfg);

  Context &c = ctx();
  sycl::queue &q = *c.q;

  try {
    ensure(q, c.vecs, sizeof(uint64_t) * 3 * CR_MAX_VECS);
    ensure(q, c.hits, sizeof(uint64_t) * std::max<uint32_t>(max_hits, 1));
    ensure(q, c.count, sizeof(unsigned long long));

    uint64_t *dvec = static_cast<uint64_t *>(c.vecs.ptr);
    uint64_t *dhits = static_cast<uint64_t *>(c.hits.ptr);
    unsigned long long *dcount = static_cast<unsigned long long *>(c.count.ptr);

    q.memcpy(dvec, xs, sizeof(uint64_t) * n);
    q.memcpy(dvec + CR_MAX_VECS, ys, sizeof(uint64_t) * n);
    q.memcpy(dvec + 2 * CR_MAX_VECS, want, sizeof(uint64_t) * n);
    q.memset(dcount, 0, sizeof(unsigned long long));
    q.wait();

    const auto t_kern = Clock::now();

    if (len == 1) {
      const size_t total = plan.l1_cands.size();
      if (total > 0) {
        ensure(q, c.prefixes, sizeof(so::PackedInst) * total);
        so::PackedInst *dcands = static_cast<so::PackedInst *>(c.prefixes.ptr);
        q.memcpy(dcands, plan.l1_cands.data(), sizeof(so::PackedInst) * total);
        q.parallel_for(sycl::range<1>{total}, [=](sycl::id<1> id) {
          const so::PackedInst p0 = dcands[id[0]];
          for (uint32_t v = 0; v < n; ++v) {
            if (so::run(&p0, 1, cfg, dvec[v], dvec[CR_MAX_VECS + v]) != dvec[2 * CR_MAX_VECS + v]) return;
          }
          sycl::atomic_ref<unsigned long long, sycl::memory_order::relaxed, sycl::memory_scope::device> cnt(*dcount);
          unsigned long long k = cnt.fetch_add(1ull);
          if (k < max_hits) dhits[k] = so::pack_cand(&p0, 1);
        });
      }
    } else if (len == 2) {
      const size_t total = plan.l2_cands.size();
      if (total > 0) {
        ensure(q, c.prefixes, sizeof(so::InstPair) * total);
        so::InstPair *dcands = static_cast<so::InstPair *>(c.prefixes.ptr);
        q.memcpy(dcands, plan.l2_cands.data(), sizeof(so::InstPair) * total);
        q.parallel_for(sycl::range<1>{total}, [=](sycl::id<1> id) {
          const so::InstPair pair = dcands[id[0]];
          so::PackedInst p[2] = {pair.i0, pair.i1};
          for (uint32_t v = 0; v < n; ++v) {
            if (so::run(p, 2, cfg, dvec[v], dvec[CR_MAX_VECS + v]) != dvec[2 * CR_MAX_VECS + v]) return;
          }
          sycl::atomic_ref<unsigned long long, sycl::memory_order::relaxed, sycl::memory_scope::device> cnt(*dcount);
          unsigned long long k = cnt.fetch_add(1ull);
          if (k < max_hits) dhits[k] = so::pack_cand(p, 2);
        });
      }
    } else {
      // L=3 or L=4: SoA prefix pre-eval + s0-factored register loop over s1s.
      const uint64_t want0 = want[0];
      for (const so::host::Bucket &b : plan.buckets) {
        const size_t P_total = b.prefixes.size();
        const size_t G_total = b.s0_groups.size();
        const size_t S1_total = b.s1s.size();
        if (P_total == 0 || G_total == 0 || S1_total == 0) continue;

        ensure(q, c.s0_groups, sizeof(so::S0Group) * G_total);
        ensure(q, c.s1s, sizeof(so::PackedInst) * S1_total);
        so::S0Group *dg = static_cast<so::S0Group *>(c.s0_groups.ptr);
        so::PackedInst *ds1 = static_cast<so::PackedInst *>(c.s1s.ptr);
        q.memcpy(dg, b.s0_groups.data(), sizeof(so::S0Group) * G_total);
        q.memcpy(ds1, b.s1s.data(), sizeof(so::PackedInst) * S1_total);

        for (size_t p_off = 0; p_off < P_total; p_off += kMaxPChunk) {
          const size_t Pc = std::min(kMaxPChunk, P_total - p_off);
          const size_t Pc_pad = (Pc + kPadAlign - 1) & ~(kPadAlign - 1);
          ensure(q, c.prefixes, sizeof(so::InstPair) * Pc);
          ensure(q, c.pre_state, sizeof(uint64_t) * n_fast * 4 * Pc);

          so::InstPair *dpre = static_cast<so::InstPair *>(c.prefixes.ptr);
          uint64_t *dstate = static_cast<uint64_t *>(c.pre_state.ptr);
          q.memcpy(dpre, b.prefixes.data() + p_off, sizeof(so::InstPair) * Pc);

          // Step A: pre-evaluate prefix register states in SoA layout.
          q.parallel_for(sycl::range<1>{Pc}, [=](sycl::id<1> id) {
            const size_t pi = id[0];
            const so::InstPair pre = dpre[pi];
            for (uint32_t v = 0; v < n_fast; ++v) {
              so::Regs r{dvec[v], dvec[CR_MAX_VECS + v], 0, 0};
              so::step(pre.i0, cfg, r);
              if (len == 4) so::step(pre.i1, cfg, r);
              dstate[(static_cast<size_t>(v) * 4 + 0) * Pc + pi] = r.r0;
              dstate[(static_cast<size_t>(v) * 4 + 1) * Pc + pi] = r.r1;
              dstate[(static_cast<size_t>(v) * 4 + 2) * Pc + pi] = r.r2;
              dstate[(static_cast<size_t>(v) * 4 + 3) * Pc + pi] = r.r3;
            }
          });

          // Step B: flat 1D launch over (g_idx, pi) with Pc_pad stride so every
          // subgroup has uniform (s0, s1) and coalesced SoA prefix loads.
          const size_t g_step = std::max<size_t>(1, static_cast<size_t>(kMaxLaunchThreads / Pc_pad));
          for (size_t g_off = 0; g_off < G_total; g_off += g_step) {
            const size_t Gc = std::min(g_step, G_total - g_off);
            const so::S0Group *dg_chunk = dg + g_off;
            const size_t n_threads = Gc * Pc_pad;

            q.parallel_for(sycl::range<1>{n_threads}, [=](sycl::id<1> id) {
              const size_t tid = id[0];
              const size_t gi = tid / Pc_pad;
              const size_t pi = tid - gi * Pc_pad;
              if (pi >= Pc) return;

              const so::S0Group grp = dg_chunk[gi];
              // Load vector 0 prefix state ONCE into scalar registers and apply s0 ONCE!
              so::Regs m0{
                  dstate[0 * Pc + pi],
                  dstate[1 * Pc + pi],
                  dstate[2 * Pc + pi],
                  dstate[3 * Pc + pi],
              };
              so::step(grp.s0, cfg, m0);

              const uint32_t s1_end = grp.s1_start + grp.s1_count;
              for (uint32_t k = grp.s1_start; k < s1_end; ++k) {
                const so::PackedInst s1 = ds1[k];
                if (so::eval_inst(s1, cfg, m0) != want0) continue;

                // Rare hit on vector 0: check remaining fast vectors 1..n_fast-1.
                bool ok = true;
                for (uint32_t v = 1; v < n_fast; ++v) {
                  so::Regs mv{
                      dstate[(static_cast<size_t>(v) * 4 + 0) * Pc + pi],
                      dstate[(static_cast<size_t>(v) * 4 + 1) * Pc + pi],
                      dstate[(static_cast<size_t>(v) * 4 + 2) * Pc + pi],
                      dstate[(static_cast<size_t>(v) * 4 + 3) * Pc + pi],
                  };
                  so::step(grp.s0, cfg, mv);
                  if (so::eval_inst(s1, cfg, mv) != dvec[2 * CR_MAX_VECS + v]) {
                    ok = false;
                    break;
                  }
                }
                if (!ok) continue;

                // Very rare hit on all fast vectors: verify remaining vectors n_fast..n-1.
                const so::InstPair pre = dpre[pi];
                so::PackedInst full[4];
                if (len == 3) {
                  full[0] = pre.i0;
                  full[1] = grp.s0;
                  full[2] = s1;
                } else {
                  full[0] = pre.i0;
                  full[1] = pre.i1;
                  full[2] = grp.s0;
                  full[3] = s1;
                }
                for (uint32_t v = n_fast; v < n; ++v) {
                  if (so::run(full, len, cfg, dvec[v], dvec[CR_MAX_VECS + v]) != dvec[2 * CR_MAX_VECS + v]) {
                    ok = false;
                    break;
                  }
                }
                if (!ok) continue;

                sycl::atomic_ref<unsigned long long, sycl::memory_order::relaxed, sycl::memory_scope::device> cnt(
                    *dcount);
                unsigned long long idx = cnt.fetch_add(1ull);
                if (idx < max_hits) dhits[idx] = so::pack_cand(full, len);
              }
            });
          }
        }
      }
    }

    q.wait_and_throw();
    const double kern_ms = ms_since(t_kern);

    unsigned long long count = 0;
    q.memcpy(&count, dcount, sizeof(count)).wait();
    const size_t stored = static_cast<size_t>(std::min<uint64_t>(count, max_hits));
    if (hits && stored > 0) {
      q.memcpy(hits, dhits, sizeof(uint64_t) * stored).wait();
      std::sort(hits, hits + stored);
    }

    stats->n_hits = count;
    stats->tested = plan.total_candidates;
    stats->kernel_ms = kern_ms;
    stats->total_ms = ms_since(t_total);
  } catch (const std::exception &e) {
    c.last_error = e.what();
    return CR_ERR_SYCL;
  }

  return CR_OK;
}
