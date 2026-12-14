import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../core/theme/colors.dart';
import '../core/services/locale_service.dart';
import '../core/services/database_service.dart';
import '../core/services/player_service.dart';
import 'nav/nav_playlists_section.dart';
import 'nav/nav_rail_header.dart';
import 'nav_rail_widgets.dart';

/// Barra de Navegación Lateral Reorganizada (Estructura Jerárquica Limpia)
/// - DESCUBRIR (Explorar, Álbumes)
/// - MI BIBLIOTECA (Toda la biblioteca, Canciones favoritas, Reproducidos recientemente, Listas desplegables)
/// - HERRAMIENTAS (IA Studio, Visualizador FFT)
/// - AJUSTES (Fijo al pie)
class TitofyNavRail extends StatefulWidget {
  final int selectedIndex;
  final int? selectedPlaylistId;
  final ValueChanged<int> onDestinationSelected;
  final ValueChanged<int> onPlaylistSelected;

  const TitofyNavRail({
    super.key,
    required this.selectedIndex,
    this.selectedPlaylistId,
    required this.onDestinationSelected,
    required this.onPlaylistSelected,
  });

  @override
  State<TitofyNavRail> createState() => _TitofyNavRailState();
}

class _TitofyNavRailState extends State<TitofyNavRail> {
  bool _playlistsExpanded = true;
  bool _initialized = false;

  @override
  Widget build(BuildContext context) {
    final loc = context.watch<LocaleService>();
    final db = context.watch<DatabaseService>();
    // El rail solo necesita saber si hay reproducción activa. No debe
    // reconstruirse con cada tick de posición del reproductor.
    final isPlaying = context.select<PlayerService, bool>(
      (player) => player.isPlaying,
    );
    final c = context.colors;
    final playlists = db.playlists;

    // Solo se aplica cuando SQLite ya cargó los ajustes; antes el valor guardado
    // nunca llegaba a leerse.
    if (!_initialized && db.isInitialized) {
      _playlistsExpanded =
          db.getSetting('nav_playlists_expanded', 'true') == 'true';
      _initialized = true;
    }

    return Container(
      width: 250,
      decoration: BoxDecoration(
        color: c.backgroundAlt,
        border: Border(right: BorderSide(color: c.glassBorder, width: 1)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const NavRailHeader(),

          // ── Lista de Navegación ────────────────────────────────────────────
          Expanded(
            child: ListView(
              padding: const EdgeInsets.symmetric(horizontal: 12),
              children: [
                // ── SECCIÓN 1: DESCUBRIR ─────────────────────────────────────
                const NavSectionHeader(title: 'DESCUBRIR'),
                NavItem(
                  icon: Icons.explore_rounded,
                  label: loc.t('explore'),
                  isSelected:
                      widget.selectedIndex == 0 &&
                      widget.selectedPlaylistId == null,
                  onTap: () => widget.onDestinationSelected(0),
                ),
                NavItem(
                  icon: Icons.album_rounded,
                  label: loc.t('albums'),
                  isSelected:
                      widget.selectedIndex == 3 &&
                      widget.selectedPlaylistId == null,
                  onTap: () => widget.onDestinationSelected(3),
                ),

                const SizedBox(height: 18),

                // ── SECCIÓN 2: MI BIBLIOTECA ─────────────────────────────────
                NavSectionHeader(title: loc.t('myMusic')),
                NavItem(
                  icon: Icons.queue_music_rounded,
                  label: 'Toda la biblioteca',
                  isSelected:
                      widget.selectedIndex == 7 &&
                      widget.selectedPlaylistId == null,
                  onTap: () => widget.onDestinationSelected(7),
                ),
                NavItem(
                  icon: Icons.favorite_rounded,
                  label: loc.t('favoriteSongs'),
                  isSelected:
                      widget.selectedIndex == 5 &&
                      widget.selectedPlaylistId == null,
                  onTap: () => widget.onDestinationSelected(5),
                ),
                NavItem(
                  icon: Icons.history_rounded,
                  label: loc.t('recentlyPlayed'),
                  isSelected:
                      widget.selectedIndex == 6 &&
                      widget.selectedPlaylistId == null,
                  onTap: () => widget.onDestinationSelected(6),
                ),

                NavPlaylistsSection(
                  playlists: playlists,
                  expanded: _playlistsExpanded,
                  selectedPlaylistId: widget.selectedPlaylistId,
                  onToggle: () {
                    setState(() => _playlistsExpanded = !_playlistsExpanded);
                    db.setSetting(
                      'nav_playlists_expanded',
                      _playlistsExpanded ? 'true' : 'false',
                    );
                  },
                  onPlaylistSelected: widget.onPlaylistSelected,
                ),

                const SizedBox(height: 18),

                // ── SECCIÓN 3: HERRAMIENTAS ──────────────────────────────────
                const NavSectionHeader(title: 'HERRAMIENTAS'),
                NavItem(
                  icon: Icons.auto_awesome_rounded,
                  label: loc.t('studio'),
                  hasBadge: true,
                  isSelected:
                      widget.selectedIndex == 1 &&
                      widget.selectedPlaylistId == null,
                  onTap: () => widget.onDestinationSelected(1),
                ),
                NavItem(
                  icon: Icons.graphic_eq_rounded,
                  label: loc.t('visualizer'),
                  isPulsing: isPlaying,
                  isSelected:
                      widget.selectedIndex == 2 &&
                      widget.selectedPlaylistId == null,
                  onTap: () => widget.onDestinationSelected(2),
                ),

                const SizedBox(height: 14),
              ],
            ),
          ),

          // ── SECCIÓN INFERIOR FIJA: AJUSTES ─────────────────────────────────
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
            decoration: BoxDecoration(
              border: Border(top: BorderSide(color: c.glassBorder, width: 0.8)),
            ),
            child: NavItem(
              icon: Icons.settings_rounded,
              label: loc.t('settings'),
              isSelected:
                  widget.selectedIndex == 4 &&
                  widget.selectedPlaylistId == null,
              onTap: () => widget.onDestinationSelected(4),
            ),
          ),
        ],
      ),
    );
  }
}
