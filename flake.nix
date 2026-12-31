{
  description = "CHRORUST: CHORAL-inspired GPU-accelerated x86-64 superoptimizer for gprust";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, rust-overlay }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
        # CUDA is unfree. Pin CUDA 12.x: CUDA 13 dropped Pascal (sm_61).
        config.allowUnfree = true;
      };
      # 12.8 is the newest CUDA that clang 20 (AdaptiveCpp's LLVM) fully supports.
      cuda = pkgs.cudaPackages_12_8;
      adaptivecpp = (pkgs.adaptivecpp.override {
        cudaSupport = true;
        cudaPackages = cuda;
      }).overrideAttrs (old: {
        postPatch = (old.postPatch or "") + ''
          substituteInPlace src/runtime/CMakeLists.txt \
            --replace-fail 'target_link_libraries(rt-backend-cuda PRIVATE acpp-rt ''${CUDA_LIBS})' \
                           'find_package(CUDAToolkit REQUIRED)
          target_link_libraries(rt-backend-cuda PRIVATE acpp-rt CUDA::cudart CUDA::cuda_driver)'
        '';
        postInstall = (old.postInstall or "") + ''
          cfg=$out/etc/AdaptiveCpp/acpp-cuda.json
          substituteInPlace $cfg \
            --replace-fail '"default-cuda-path" : "${cuda.cuda_nvcc}"' \
                           '"default-cuda-path" : "${cuda.cudatoolkit}"' \
            --replace-fail '"default-cuda-cxx-flags" : "' \
                           '"default-cuda-cxx-flags" : "--target=x86_64-linux-gnu '
        '';
      });
      rust = pkgs.rust-bin.selectLatestNightlyWith (tc: tc.default.override {
        extensions = [ "rustc-dev" "llvm-tools" "rust-src" ];
      });
      llvm = pkgs.llvmPackages_20;
      spirv-llvm-translator-acpp = (pkgs.spirv-llvm-translator.override {
        llvm = llvm.llvm;
      }).overrideAttrs (old: {
        postPatch = (old.postPatch or "") + ''
          substituteInPlace lib/SPIRV/SPIRVInternal.h \
            --replace-fail $'enum SPIRAddressSpace {\n  SPIRAS_Private,\n  SPIRAS_Global,\n  SPIRAS_Constant,\n  SPIRAS_Local,\n  SPIRAS_Generic,' \
                           $'enum SPIRAddressSpace {\n  SPIRAS_Generic,\n  SPIRAS_Global,\n  SPIRAS_Constant,\n  SPIRAS_Local,\n  SPIRAS_Private,'
        '';
      });
      adaptivecpp-intel = (pkgs.adaptivecpp.override {
        cudaSupport = false;
        openclSupport = true;
      }).overrideAttrs (old: {
        nativeBuildInputs = (old.nativeBuildInputs or []) ++ [
          pkgs.python3
          pkgs.autoAddDriverRunpath
        ];
        buildInputs = (old.buildInputs or []) ++ [
          pkgs.level-zero
          pkgs.ocl-icd
          pkgs.opencl-headers
          pkgs.opencl-clhpp
        ];
        cmakeFlags = (old.cmakeFlags or []) ++ [
          "-DWITH_LEVEL_ZERO_BACKEND=ON"
          "-DOpenCL_INCLUDE_DIR=${pkgs.opencl-headers}/include"
          "-DOpenCL_LIBRARY=${pkgs.ocl-icd}/lib/libOpenCL.so"
        ];
        postPatch = (old.postPatch or "") + ''
          python3 -c '
from pathlib import Path

p = Path("src/compiler/llvm-to-backend/CMakeLists.txt")
s = p.read_text()
start = s.index("ExternalProject_Add(LLVMSpirvTranslator")
end = s.index("target_compile_definitions(llvm-to-spirv PRIVATE", start)
p.write_text(s[:start] + s[end:])

p2 = Path("src/runtime/CMakeLists.txt")
s2 = p2.read_text()
s_start = s2.index("if(WITH_OPENCL_BACKEND)")
s_end = s2.index("add_library(rt-backend-ocl SHARED", s_start)
replacement = """if(WITH_OPENCL_BACKEND)
  add_library(ocl-headers INTERFACE)
  target_include_directories(ocl-headers INTERFACE "${pkgs.opencl-headers}/include")
  add_library(ocl-cxx-headers INTERFACE)
  target_include_directories(ocl-cxx-headers INTERFACE "${pkgs.opencl-clhpp}/include")

"""
p2.write_text(s2[:s_start] + replacement + s2[s_end:])
'
          substituteInPlace src/runtime/CMakeLists.txt \
            --replace-fail 'target_link_libraries(rt-backend-ze PRIVATE acpp-rt -lze_loader)' \
                           'target_link_libraries(rt-backend-ze PRIVATE acpp-rt ${pkgs.level-zero}/lib/libze_loader.so)'
        '';
        postInstall = (old.postInstall or "") + ''
          mkdir -p $out/lib/hipSYCL/ext/llvm-spirv/bin
          ln -s ${spirv-llvm-translator-acpp}/bin/llvm-spirv $out/lib/hipSYCL/ext/llvm-spirv/bin/llvm-spirv
        '';
      });
    in {
      packages.${system} = {
        inherit adaptivecpp adaptivecpp-intel spirv-llvm-translator-acpp;
      };

      devShells.${system} = {
        default = pkgs.mkShell {
          packages = [
            adaptivecpp
            cuda.cuda_nvcc
            cuda.cuda_cudart
            rust
            llvm.clang
            llvm.lld
            pkgs.mold
            pkgs.cmake
            pkgs.ninja
            pkgs.pkg-config
            pkgs.z3
            pkgs.bitwuzla
          ];
          CUDA_PATH = "${cuda.cudatoolkit}";
          hardeningDisable = [ "all" ];
          NIX_CC_WRAPPER_SUPPRESS_TARGET_WARNING = "1";
          shellHook = ''
            export LD_LIBRARY_PATH=/run/opengl-driver/lib''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}
          '';
        };

        intel = pkgs.mkShell {
          packages = [
            adaptivecpp-intel
            rust
            llvm.clang
            llvm.lld
            pkgs.mold
            pkgs.cmake
            pkgs.ninja
            pkgs.pkg-config
            pkgs.z3
            pkgs.bitwuzla
          ];
          CHRORUST_ACPP_TARGETS = "generic";
          hardeningDisable = [ "all" ];
          NIX_CC_WRAPPER_SUPPRESS_TARGET_WARNING = "1";
          shellHook = ''
            export LD_LIBRARY_PATH=/run/opengl-driver/lib''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}
          '';
        };
      };
    };
}
