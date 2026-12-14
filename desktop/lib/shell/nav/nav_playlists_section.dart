import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../core/models/playlist_model.dart';
import '../../core/services/locale_service.dart';
import '../../core/theme/colors.dart';
import '../../features/music/create_playlist_dialog.dart';
import '../../features/music/import_youtube_dialog.dart';
import '../nav_rail_widgets.dart';

/// Sub-sección desplegable de listas de reproducción de la barra lateral.
class NavPlaylistsSection extends StatelessWidget {
  final List<PlaylistModel> playlists;
  final bool expanded;
  final int? selectedPlaylistId;
  final VoidCallback onToggle;
  final ValueChanged<int> onPlaylistSelected;

  const NavPlaylistsSection({
    super.key,
    required this.playlists,
    required this.expanded,
    required this.selectedPlaylistId,
    required this.onToggle,
    required this.onPlaylistSelected,
  });

  @override
  Widget build(BuildContext context) {
    final loc = context.watch<LocaleService>();
    final c = context.colors;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        // ── SUB-SECCIÓN: LISTAS DE REPRODUCCIÓN (Desplegable Interactivo)
        const SizedBox(height: 4),
        Container(
          margin: const EdgeInsets.only(top: 2, bottom: 2),
          padding: const EdgeInsets.symmetric(
            horizontal: 2,
            vertical: 2,
          ),
          child: Row(
            children: [
              // Cabecera interactiva con toggle desplegable
              Expanded(
                child: InkWell(
                  onTap: onToggle,
                  borderRadius: BorderRadius.circular(6),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 4,
                      vertical: 4,
                    ),
                    child: Row(
                      children: [
                        AnimatedRotation(
                          turns: expanded ? 0 : -0.25,
                          duration: const Duration(milliseconds: 200),
                          child: Icon(
                            Icons.expand_more_rounded,
                            size: 16,
                            color: c.textMuted,
                          ),
                        ),
                        const SizedBox(width: 4),
                        Expanded(
                          child: Text(
                            loc.t('playlists').toUpperCase(),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(
                              color: c.textMuted,
                              fontSize: 10,
                              fontWeight: FontWeight.w700,
                              letterSpacing: 0.8,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
              const SizedBox(width: 4),

              // Botón [+] con menú: Crear lista o Importar YouTube
              PopupMenuButton<String>(
                tooltip: 'Añadir o importar lista',
                padding: EdgeInsets.zero,
                constraints: const BoxConstraints(),
                splashRadius: 14,
                icon: Icon(
                  Icons.add_rounded,
                  size: 18,
                  color: c.textMuted,
                ),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(12),
                ),
                color: c.surface,
                onSelected: (value) async {
                  if (value == 'create') {
                    final created = await CreatePlaylistDialog.show(
                      context,
                    );
                    if (created != null) {
                      onPlaylistSelected(created.id);
                    }
                  } else if (value == 'youtube') {
                    final created = await ImportYouTubeDialog.show(
                      context,
                    );
                    if (created != null) {
                      onPlaylistSelected(created.id);
                    }
                  }
                },
                itemBuilder: (ctx) => [
                  PopupMenuItem(
                    value: 'create',
                    child: Row(
                      children: [
                        Icon(
                          Icons.playlist_add_rounded,
                          size: 18,
                          color: c.primary,
                        ),
                        const SizedBox(width: 10),
                        Text(
                          'Nueva lista de reproducción',
                          style: TextStyle(
                            color: c.textPrimary,
                            fontSize: 13,
                          ),
                        ),
                      ],
                    ),
                  ),
                  PopupMenuItem(
                    value: 'youtube',
                    child: Row(
                      children: [
                        const Icon(
                          Icons.smart_display_outlined,
                          size: 18,
                          color: Colors.redAccent,
                        ),
                        const SizedBox(width: 10),
                        Text(
                          'Importar desde YouTube / YT Music',
                          style: TextStyle(
                            color: c.textPrimary,
                            fontSize: 13,
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ],
          ),
        ),

        // Contenido Desplegable de Listas de Reproducción
        AnimatedCrossFade(
          firstChild: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (playlists.isEmpty)
                Padding(
                  padding: const EdgeInsets.only(
                    left: 12,
                    top: 4,
                    bottom: 4,
                  ),
                  child: InkWell(
                    onTap: () async {
                      final created = await CreatePlaylistDialog.show(
                        context,
                      );
                      if (created != null) {
                        onPlaylistSelected(created.id);
                      }
                    },
                    borderRadius: BorderRadius.circular(8),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 10,
                        vertical: 6,
                      ),
                      child: Row(
                        children: [
                          Icon(
                            Icons.add_circle_outline_rounded,
                            size: 14,
                            color: c.textMuted,
                          ),
                          const SizedBox(width: 8),
                          Expanded(
                            child: Text(
                              '+ Crear primera lista',
                              style: TextStyle(
                                color: c.textMuted,
                                fontSize: 11.5,
                                fontWeight: FontWeight.w500,
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                )
              else ...[
                ...playlists.map((pl) {
                  final isSelected = selectedPlaylistId == pl.id;
                  return NavPlaylistItem(
                    playlist: pl,
                    isSelected: isSelected,
                    onTap: () => onPlaylistSelected(pl.id),
                  );
                }),
                // Acceso rápido directo dentro del submenú para importar playlist
                Padding(
                  padding: const EdgeInsets.only(
                    left: 8,
                    top: 4,
                    bottom: 2,
                  ),
                  child: InkWell(
                    onTap: () async {
                      final created = await ImportYouTubeDialog.show(
                        context,
                      );
                      if (created != null) {
                        onPlaylistSelected(created.id);
                      }
                    },
                    borderRadius: BorderRadius.circular(8),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 8,
                        vertical: 5,
                      ),
                      child: Row(
                        children: [
                          const Icon(
                            Icons.smart_display_outlined,
                            size: 14,
                            color: Colors.redAccent,
                          ),
                          const SizedBox(width: 8),
                          Text(
                            '+ Importar playlist',
                            style: TextStyle(
                              fontSize: 11.5,
                              color: c.textMuted,
                              fontWeight: FontWeight.w500,
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ],
            ],
          ),
          secondChild: const SizedBox.shrink(),
          crossFadeState: expanded
              ? CrossFadeState.showFirst
              : CrossFadeState.showSecond,
          duration: const Duration(milliseconds: 200),
        ),
      ],
    );
  }
}
