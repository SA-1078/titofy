# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
server/routes_lyrics.py — Endpoints de letras y YouTube.
"""


from fastapi import APIRouter, HTTPException

from logger import get_logger
from lyric_config import get_config
from server.schemas import (
    ResolveLyricsRequest,
    ExtractYouTubeRequest,
    YouTubeStreamRequest,
    YouTubeDownloadRequest,
)

log = get_logger("api")
cfg = get_config()
router = APIRouter()


@router.post("/lyrics/resolve")
async def resolve_lyrics(req: ResolveLyricsRequest):
    """Resuelve la letra de una canción usando el motor híbrido (Caché → Online → Forced Alignment → Whisper)."""
    from lyrics.resolver import LyricsResolver
    resolver = LyricsResolver()

    try:
        data = await resolver.resolve_async(
            artist=req.artist,
            title=req.title,
            duration=req.duration,
            audio_path=req.audio_path,
            mode=req.mode or "auto",
            model_name=req.model or "small",
            language=req.language or "auto",
            output_lrc=req.output_path,
            force=bool(req.force),
        )
        if data is None:
            raise HTTPException(status_code=404, detail="No se encontraron letras para esta canción")
        return data.to_dict()
    except HTTPException:
        raise
    except (ValueError, FileNotFoundError) as e:
        log.warning(f"No se pudo resolver letra: {e}")
        raise HTTPException(status_code=404, detail=str(e))
    except Exception as e:
        import traceback
        log.error(f"Error en /lyrics/resolve: {e}\n{traceback.format_exc()}")
        raise HTTPException(status_code=500, detail=str(e))


@router.post("/youtube/playlist")
def extract_youtube_playlist(req: ExtractYouTubeRequest):
    """
    Extrae los metadatos de una playlist o vídeo de YouTube / YouTube Music
    sin descargar ningún archivo de audio (modo metadatos primero).
    """
    from youtube.extractor import extract_youtube_metadata
    try:
        data = extract_youtube_metadata(req.url)
        return data
    except ValueError as e:
        raise HTTPException(status_code=400, detail=str(e))
    except Exception as e:
        log.error(f"Error al extraer playlist de YouTube: {e}")
        raise HTTPException(status_code=500, detail=str(e))


@router.post("/youtube/stream")
def get_youtube_stream(req: YouTubeStreamRequest):
    """
    Obtiene la URL directa de streaming de audio para reproducir vía media_kit.
    """
    from youtube.extractor import get_youtube_audio_stream_url
    try:
        data = get_youtube_audio_stream_url(req.video_id)
        return data
    except ValueError as e:
        raise HTTPException(status_code=400, detail=str(e))
    except Exception as e:
        log.error(f"Error al obtener stream de YouTube: {e}")
        raise HTTPException(status_code=500, detail=str(e))


@router.post("/youtube/download")
def download_youtube_track(req: YouTubeDownloadRequest):
    """
    Descarga el audio de una pista de YouTube en segundo plano a la carpeta local.
    """
    from youtube.extractor import download_youtube_audio_track
    try:
        data = download_youtube_audio_track(
            video_id=req.video_id,
            title=req.title,
            artist=req.artist,
            target_folder=req.target_folder,
        )
        return data
    except ValueError as e:
        raise HTTPException(status_code=400, detail=str(e))
    except Exception as e:
        log.error(f"Error al descargar pista de YouTube: {e}")
        raise HTTPException(status_code=500, detail=str(e))
