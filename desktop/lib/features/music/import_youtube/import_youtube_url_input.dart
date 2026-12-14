import 'package:flutter/material.dart';
import '../../../core/theme/colors.dart';

/// Campo de enlace + botón "Analizar" (paso 1 del diálogo de importación).
class ImportYouTubeUrlInput extends StatelessWidget {
  final TextEditingController urlCtrl;
  final bool isAnalyzing;
  final VoidCallback onAnalyze;

  const ImportYouTubeUrlInput({
    super.key,
    required this.urlCtrl,
    required this.isAnalyzing,
    required this.onAnalyze,
  });

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
      Text(
        'Pega el enlace de una lista o vídeo:',
        style: TextStyle(color: c.textSecondary, fontSize: 13, fontWeight: FontWeight.w500),
      ),
      const SizedBox(height: 8),
      Row(
        children: [
          Expanded(
            child: TextField(
              controller: urlCtrl,
              autofocus: true,
              style: TextStyle(color: c.textPrimary, fontSize: 13.5),
              decoration: InputDecoration(
                hintText: 'https://music.youtube.com/playlist?list=...',
                hintStyle: TextStyle(color: c.textMuted.withOpacity(0.6)),
                filled: true,
                fillColor: c.surfaceLight,
                contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(12),
                  borderSide: BorderSide(color: c.surfaceLight),
                ),
                enabledBorder: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(12),
                  borderSide: BorderSide(color: c.surfaceLight),
                ),
                focusedBorder: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(12),
                  borderSide: BorderSide(color: c.primary, width: 1.5),
                ),
              ),
              onSubmitted: (_) => onAnalyze(),
            ),
          ),
          const SizedBox(width: 10),
          ElevatedButton(
            onPressed: isAnalyzing ? null : onAnalyze,
            style: ElevatedButton.styleFrom(
              backgroundColor: c.primary,
              foregroundColor: c.textOnPrimary,
              padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 15),
              shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
              elevation: 0,
            ),
            child: isAnalyzing
                ? const SizedBox(
                    width: 18,
                    height: 18,
                    child: CircularProgressIndicator(strokeWidth: 2, color: Colors.white),
                  )
                : const Text('Analizar', style: TextStyle(fontWeight: FontWeight.bold)),
          ),
        ],
      ),
      ],
    );
  }
}
