import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../../../core/theme/colors.dart';
import '../../../../core/services/player_service.dart';
import '../../../../core/services/library_service.dart';

/// Columna izquierda: portada, título, artista y botón de favoritos.
/// Aislada en RepaintBoundary: portada y sombra quedan cacheadas como textura fija en GPU.
class KaraokeArtworkColumn extends StatelessWidget {
  final PlayerService player;

  const KaraokeArtworkColumn({super.key, required this.player});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return RepaintBoundary(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 40),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Center(
              child: Container(
                width: 230,
                height: 230,
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(22),
                  gradient: c.primaryGradient,
                  boxShadow: [
                    BoxShadow(
                      color: c.primary.withValues(alpha: 0.35),
                      blurRadius: 30,
                      offset: const Offset(0, 10),
                    ),
                  ],
                ),
                clipBehavior: Clip.antiAlias,
                child: player.currentArtwork != null
                    ? Image.memory(
                        player.currentArtwork!,
                        fit: BoxFit.cover,
                        gaplessPlayback: true,
                      )
                    : const Center(
                        child: Icon(
                          Icons.music_note_rounded,
                          size: 70,
                          color: Colors.white,
                        ),
                      ),
              ),
            ),
            const SizedBox(height: 20),
            Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                Flexible(
                  child: Column(
                    children: [
                      Text(
                        player.currentTitle,
                        style: TextStyle(
                          fontSize: 20,
                          fontWeight: FontWeight.w800,
                          color: c.textPrimary,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        textAlign: TextAlign.center,
                      ),
                      const SizedBox(height: 4),
                      Text(
                        player.currentArtist,
                        style: TextStyle(
                          fontSize: 13,
                          color: c.textSecondary,
                          fontWeight: FontWeight.w500,
                        ),
                        textAlign: TextAlign.center,
                      ),
                    ],
                  ),
                ),
                if (player.currentTrack != null)
                  Consumer<LibraryService>(
                    builder: (context, lib, _) {
                      final isFav = lib.isFavorite(player.currentTrack!);
                      return Padding(
                        padding: const EdgeInsets.only(left: 8),
                        child: IconButton(
                          tooltip: isFav
                              ? 'Quitar de favoritos'
                              : 'Añadir a canciones favoritas',
                          icon: Icon(
                            isFav
                                ? Icons.favorite_rounded
                                : Icons.favorite_border_rounded,
                            color: isFav ? c.primary : c.textMuted,
                            size: 24,
                          ),
                          splashRadius: 20,
                          onPressed: () =>
                              lib.toggleFavorite(player.currentTrack!),
                        ),
                      );
                    },
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
