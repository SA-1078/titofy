# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
cuda/soporte_para_cuda.py — Titofy
Módulo dedicado y autónomo para la gestión y detección de GPU NVIDIA CUDA y carga de DLLs en Windows.

Puede ejecutarse de forma independiente desde terminal:
    python -m cuda.soporte_para_cuda
"""

import os
import sys
import subprocess
from logger import get_logger

log = get_logger("cuda")

# Asegurar que la raíz de backend esté en sys.path
backend_dir = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if backend_dir not in sys.path:
    sys.path.insert(0, backend_dir)

ANSI_YELLOW = "\033[33m"
ANSI_RESET = "\033[0m"


def yellow(text: str) -> str:
    """Devuelve el texto formateado en amarillo ANSI."""
    return f"{ANSI_YELLOW}{text}{ANSI_RESET}"


def print_yellow(text: str) -> None:
    """Imprime texto en amarillo tolerando pipes cerrados."""
    try:
        print(yellow(text))
    except (BrokenPipeError, OSError):
        pass


def _preload_linux_cuda_libs() -> None:
    """Linux: las ruedas pip `nvidia-cublas-cu12`/`nvidia-cudnn-cu12` dejan las .so en
    site-packages/nvidia/*/lib, fuera del buscador del cargador. Se precargan con
    RTLD_GLOBAL para que ctranslate2 las encuentre sin tocar LD_LIBRARY_PATH."""
    import ctypes
    import glob
    import site
    roots = list(site.getsitepackages())
    for pkg, patterns in (
        ("cublas", ["libcublasLt.so.12", "libcublas.so.12"]),
        ("cuda_nvrtc", ["libnvrtc.so.12"]),
        ("cudnn", ["libcudnn_graph.so.9", "libcudnn_ops.so.9", "libcudnn_cnn.so.9",
                   "libcudnn_adv.so.9", "libcudnn_engines_precompiled.so.9",
                   "libcudnn_engines_runtime_compiled.so.9", "libcudnn_heuristic.so.9", "libcudnn.so.9"]),
    ):
        for root in roots:
            for pat in patterns:
                for lib in glob.glob(os.path.join(root, "nvidia", pkg, "lib", pat)):
                    try:
                        ctypes.CDLL(lib, mode=ctypes.RTLD_GLOBAL)
                    except OSError as exc:
                        log.debug(f"No se pudo precargar {lib}: {exc}")


def setup_cuda_dlls() -> None:
    """
    Solución de Carga de DLLs para Windows CUDA, cuBLAS, cuDNN y PyAV.
    Agrega directorios binarios de PyInstaller (_MEIPASS), entornos virtuales,
    paquetes locales nvidia y CUDA_PATH al PATH de DLLs de Windows.
    """
    os.environ["PYTORCH_CUDA_ALLOC_CONF"] = "expandable_segments:True"

    if os.name == "nt":
        candidates: list[str] = []
        if getattr(sys, "frozen", False):
            base_dir = getattr(sys, "_MEIPASS", os.path.dirname(sys.executable))
            candidates.append(base_dir)
            candidates.append(os.path.dirname(sys.executable))
        else:
            candidates.append(backend_dir)

        venv_root = os.path.dirname(os.path.dirname(sys.executable))
        site_packages = os.path.join(venv_root, "Lib", "site-packages")
        if os.path.exists(site_packages):
            candidates.append(site_packages)

        for base in list(candidates):
            for pkg in ["cublas", "cudnn", "cuda_nvrtc", "cuda_runtime"]:
                candidates.append(os.path.join(base, "nvidia", pkg, "bin"))
                candidates.append(os.path.join(base, pkg, "bin"))
                candidates.append(os.path.join(base, "nvidia", pkg))
            candidates.append(os.path.join(base, "av.libs"))

        cuda_path = os.environ.get("CUDA_PATH")
        if cuda_path:
            candidates.append(os.path.join(cuda_path, "bin"))

        for d in dict.fromkeys(os.path.abspath(p) for p in candidates if os.path.isdir(p)):
            try:
                os.add_dll_directory(d)
            except Exception:
                pass
            cur_path = os.environ.get("PATH", "")
            if d not in cur_path:
                os.environ["PATH"] = d + os.pathsep + cur_path
    else:
        _preload_linux_cuda_libs()


def _get_nvidia_gpu_name() -> str:
    """Intenta obtener el nombre comercial de la GPU mediante nvidia-smi."""
    try:
        out = subprocess.check_output(
            ["nvidia-smi", "--query-gpu=name", "--format=csv,noheader"],
            text=True,
            timeout=2,
            creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
        )
        first_line = out.strip().splitlines()[0]
        if first_line:
            return first_line.strip()
    except Exception:
        pass
    return "NVIDIA CUDA GPU"


def _cuda_libs_loadable() -> bool:
    """En Linux/macOS comprueba que libcublas.so.12 pueda cargarse (ctranslate2 solo cuenta
    dispositivos: sin esta librería la transcripción falla más tarde con GPU "disponible")."""
    if os.name == "nt":
        return True
    import ctypes
    try:
        ctypes.CDLL("libcublas.so.12")
        return True
    except OSError:
        return False


def detect_device() -> tuple[str, str]:
    """Detecta automáticamente si hay GPU CUDA disponible y funcional para faster-whisper o PyTorch."""
    setup_cuda_dlls()

    # 1. Priorizar CTranslate2 (motor primario faster-whisper nativo en C++)
    try:
        import ctranslate2
        if os.environ.get("TITOFY_FORCE_CPU") == "1":
            return "cpu", "CPU"
        if ctranslate2.get_cuda_device_count() > 0:
            if _cuda_libs_loadable():
                return "cuda", _get_nvidia_gpu_name()
            log.warning(
                "GPU NVIDIA detectada pero faltan las librerías CUDA 12 (libcublas). "
                "Usando CPU; para GPU: pip install nvidia-cublas-cu12 nvidia-cudnn-cu12"
            )
    except Exception as exc:
        log.debug(f"CTranslate2 CUDA no disponible: {exc}")

    # 2. Probar PyTorch (si está instalado en entorno dev)
    try:
        import torch
        if torch.cuda.is_available():
            torch.cuda.init()
            if torch.cuda.device_count() > 0:
                _ = torch.zeros(1, device="cuda")
                name = torch.cuda.get_device_name(0)
                return "cuda", name
    except Exception as exc:
        print_yellow(f"  ⚠️  CUDA no disponible o fallo de driver ({exc}). Fallback a CPU.")

    return "cpu", "CPU"


__all__ = [
    "setup_cuda_dlls",
    "_get_nvidia_gpu_name",
    "detect_device",
    "print_yellow",
    "yellow",
]

if __name__ == "__main__":
    dev, name = detect_device()
    print(f"Dispositivo detectado: {dev} ({name})")
