import '../../../core/services/database_service.dart';
import '../../visualizer/spectrum_controller.dart';

/// Restaura tema y modo del visualizador guardados en ajustes (y migra modos heredados).
void restoreVisualizerPrefs(
  DatabaseService db,
  SpectrumController controller, {
  required bool hasInitialMode,
}) {
    final savedTheme = db.getSetting('visualizer_theme');
    if (savedTheme != null) {
      for (final t in VisualizerTheme.values) {
        if (t.name == savedTheme) {
          controller.setTheme(t);
          break;
        }
      }
    }

    final savedMode = db.getSetting('visualizer_mode');
    if (savedMode != null && !hasInitialMode) {
      if (savedMode == 'hybrid') {
        controller.setMode(VisualizerMode.spectrumOnly);
        db.setSetting('visualizer_mode', VisualizerMode.spectrumOnly.name);
        db.setSetting('spectrum_show_lyrics', 'true');
      } else if (savedMode == 'cliSpectrum') {
        controller.setMode(VisualizerMode.spectrumOnly);
        db.setSetting('visualizer_mode', VisualizerMode.spectrumOnly.name);
      } else if (savedMode == 'cliClassic') {
        controller.setMode(VisualizerMode.lyricsOnly);
        db.setSetting('visualizer_mode', VisualizerMode.lyricsOnly.name);
      } else {
        for (final m in VisualizerMode.values) {
          if (m.name == savedMode) {
            controller.setMode(m);
            break;
          }
        }
      }
    }
}
