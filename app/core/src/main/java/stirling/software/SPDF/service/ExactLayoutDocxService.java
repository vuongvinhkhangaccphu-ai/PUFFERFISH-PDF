package stirling.software.SPDF.service;

import static java.nio.charset.StandardCharsets.UTF_8;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.TimeUnit;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

import javax.imageio.ImageIO;

import org.apache.pdfbox.pdmodel.PDDocument;
import org.apache.pdfbox.pdmodel.PDPage;
import org.apache.pdfbox.pdmodel.common.PDRectangle;
import org.apache.pdfbox.pdmodel.font.PDFont;
import org.apache.pdfbox.pdmodel.graphics.color.PDColor;
import org.apache.pdfbox.rendering.ImageType;
import org.apache.pdfbox.rendering.PDFRenderer;
import org.apache.pdfbox.rendering.PageDrawer;
import org.apache.pdfbox.rendering.PageDrawerParameters;
import org.apache.pdfbox.text.PDFTextStripper;
import org.apache.pdfbox.text.TextPosition;
import org.apache.pdfbox.util.Matrix;
import org.apache.pdfbox.util.Vector;
import org.springframework.stereotype.Service;

import lombok.extern.slf4j.Slf4j;

/**
 * High-fidelity PDF to DOCX conversion modes designed to prevent page-break shifts:
 *
 * <ul>
 *   <li>{@code exact}: Exact-coordinate Word frames ({@code w:framePr}) over a clean graphic/table/
 *       math background layer, with hard per-page section dimensions so every PDF page maps 1:1 to
 *       its Word page.
 *   <li>{@code exact_image}: Full-page 220-DPI image pages sized 1:1 to each PDF page.
 *   <li>{@code word_com}: Uses locally installed Microsoft Word COM engine on Windows (offline).
 * </ul>
 */
@Service
@Slf4j
public class ExactLayoutDocxService {

    private static final float EXACT_BG_DPI = 180f;
    private static final float IMAGE_LOCKED_DPI = 220f;
    private static final long TWIPS_PER_PT = 20L;
    private static final long EMU_PER_PT = 12_700L;
    private static final long WORD_COM_TIMEOUT_SECONDS = 120L;

    public void convertExact(PDDocument document, Path outputPath, boolean imageOnly)
            throws IOException {
        int pageCount = document.getNumberOfPages();
        if (pageCount <= 0) {
            throw new IOException("PDF document has no pages");
        }

        PDFRenderer renderer =
                imageOnly ? new PDFRenderer(document) : new BackgroundOnlyPdfRenderer(document);
        float dpi = imageOnly ? IMAGE_LOCKED_DPI : EXACT_BG_DPI;

        List<PageSnapshot> snapshots = new ArrayList<>(pageCount);
        for (int i = 0; i < pageCount; i++) {
            PDPage page = document.getPage(i);
            PDRectangle box = effectivePageBox(page);
            float widthPt = box.getWidth();
            float heightPt = box.getHeight();

            BufferedImage rendered = renderer.renderImageWithDPI(i, dpi, ImageType.RGB);
            ByteArrayOutputStream pngOut = new ByteArrayOutputStream();
            ImageIO.write(rendered, "png", pngOut);

            List<TextFrame> frames = imageOnly ? List.of() : extractPageFrames(document, i + 1);
            snapshots.add(new PageSnapshot(i + 1, widthPt, heightPt, pngOut.toByteArray(), frames));
        }

        writeDocxPackage(snapshots, outputPath);
    }

    public void convertWithWindowsWord(Path inputPdf, Path outputDocx) throws IOException {
        String osName = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
        if (!osName.contains("win")) {
            throw new IOException(
                    "Che do Microsoft Word Engine chi ho tro tren Windows. Hay chon che do 'Giu nguyen bo cuc (Chong nhay trang)' (exact).");
        }

        String pdfAbs = inputPdf.toAbsolutePath().toString();
        String docxAbs = outputDocx.toAbsolutePath().toString();

        String psScript =
                "$ErrorActionPreference = 'Stop'\n"
                        + "$inPath = $env:PF_WORD_IN\n"
                        + "$outPath = $env:PF_WORD_OUT\n"
                        + "$word = $null\n"
                        + "$doc = $null\n"
                        + "try {\n"
                        + "  $word = New-Object -ComObject Word.Application\n"
                        + "  $word.Visible = $false\n"
                        + "  $word.DisplayAlerts = 0\n"
                        + "  $word.ScreenUpdating = $false\n"
                        + "  $doc = $word.Documents.Open($inPath, $false, $true, $false)\n"
                        + "  $doc.SaveAs2([ref]$outPath, [ref]16)\n"
                        + "} finally {\n"
                        + "  if ($doc -ne $null) { try { $doc.Close(0) } catch {} }\n"
                        + "  if ($word -ne $null) { try { $word.Quit(0) } catch {} }\n"
                        + "  if ($doc -ne $null) { try { [System.Runtime.InteropServices.Marshal]::ReleaseComObject($doc) | Out-Null } catch {} }\n"
                        + "  if ($word -ne $null) { try { [System.Runtime.InteropServices.Marshal]::ReleaseComObject($word) | Out-Null } catch {} }\n"
                        + "}\n";

        ProcessBuilder pb =
                new ProcessBuilder(
                        "powershell.exe",
                        "-NoProfile",
                        "-NonInteractive",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-Command",
                        psScript);
        pb.environment().put("PF_WORD_IN", pdfAbs);
        pb.environment().put("PF_WORD_OUT", docxAbs);
        pb.redirectErrorStream(true);

        Process process = pb.start();
        String output;
        try {
            boolean finished = process.waitFor(WORD_COM_TIMEOUT_SECONDS, TimeUnit.SECONDS);
            if (!finished) {
                process.destroyForcibly();
                throw new IOException("Microsoft Word COM conversion timed out");
            }
            output = new String(process.getInputStream().readAllBytes(), UTF_8).trim();
        } catch (InterruptedException e) {
            process.destroyForcibly();
            Thread.currentThread().interrupt();
            throw new IOException("Microsoft Word COM conversion interrupted", e);
        }

        if (process.exitValue() != 0
                || !Files.isRegularFile(outputDocx)
                || Files.size(outputDocx) == 0) {
            log.warn("Word COM conversion failed (exit={}): {}", process.exitValue(), output);
            throw new IOException(
                    "Khong the goi Microsoft Word tren may (co the chua cai Microsoft Word hoac Word dang bi khoa). Chi tiet: "
                            + truncate(output, 240));
        }
    }

    private static String truncate(String s, int max) {
        if (s == null) {
            return "";
        }
        return s.length() <= max ? s : s.substring(0, max) + "...";
    }

    private static PDRectangle effectivePageBox(PDPage page) {
        PDRectangle box = page.getCropBox();
        if (box == null) {
            box = page.getMediaBox();
        }
        if (box == null) {
            return PDRectangle.A4;
        }
        int rotation = ((page.getRotation() % 360) + 360) % 360;
        if (rotation == 90 || rotation == 270) {
            return new PDRectangle(box.getHeight(), box.getWidth());
        }
        return box;
    }

    private static boolean isMathOrSymbolFont(PDFont font) {
        if (font == null || font.getName() == null) {
            return false;
        }
        String name = font.getName().toLowerCase(Locale.ROOT);
        return name.contains("cambriamath")
                || name.contains("cambria-math")
                || name.contains("symbol")
                || name.contains("wingding")
                || name.contains("webding")
                || name.contains("mte")
                || name.contains("cmmi")
                || name.contains("cmsy")
                || name.contains("cmex");
    }

    private static final class BackgroundOnlyPdfRenderer extends PDFRenderer {

        BackgroundOnlyPdfRenderer(PDDocument document) {
            super(document);
        }

        @Override
        protected PageDrawer createPageDrawer(PageDrawerParameters parameters) throws IOException {
            return new NonBodyTextPageDrawer(parameters);
        }
    }

    private static final class NonBodyTextPageDrawer extends PageDrawer {

        NonBodyTextPageDrawer(PageDrawerParameters parameters) throws IOException {
            super(parameters);
        }

        @Override
        protected void showGlyph(
                Matrix textRenderingMatrix, PDFont font, int code, Vector displacement)
                throws IOException {
            // Keep math/symbol glyphs on the graphic background layer so stacked fractions and
            // equation symbols remain 100% pixel-exact; suppress regular body text because it is
            // emitted as editable native Word frames on top.
            if (isMathOrSymbolFont(font)) {
                super.showGlyph(textRenderingMatrix, font, code, displacement);
            }
        }
    }

    private List<TextFrame> extractPageFrames(PDDocument document, int oneBasedPage)
            throws IOException {
        GlyphCollector collector = new GlyphCollector();
        collector.setSortByPosition(true);
        collector.setStartPage(oneBasedPage);
        collector.setEndPage(oneBasedPage);
        collector.getText(document);
        return buildFrames(collector.glyphs);
    }

    private static final class GlyphCollector extends PDFTextStripper {
        final List<GlyphItem> glyphs = new ArrayList<>();

        GlyphCollector() throws IOException {
            super();
        }

        @Override
        protected void processTextPosition(TextPosition text) {
            String unicode = text.getUnicode();
            if (unicode == null || unicode.isEmpty()) {
                return;
            }
            PDFont font = text.getFont();
            if (isMathOrSymbolFont(font)) {
                return;
            }
            float x = text.getXDirAdj();
            float baselineY = text.getYDirAdj();
            float width = Math.max(0f, text.getWidthDirAdj());
            float height = Math.max(1f, text.getHeightDir());
            float fontSizePt = resolveFontSizePt(text);
            String rawFont =
                    font != null && font.getName() != null ? font.getName() : "Times New Roman";
            String colorHex = extractRgbHex(getGraphicsState().getNonStrokingColor());
            glyphs.add(
                    new GlyphItem(
                            unicode,
                            x,
                            baselineY,
                            width,
                            height,
                            fontSizePt,
                            normalizeFontFamily(rawFont),
                            isBoldFont(rawFont),
                            isItalicFont(rawFont),
                            colorHex));
        }

        private static float resolveFontSizePt(TextPosition text) {
            Matrix tm = text.getTextMatrix();
            float scaleY = tm != null ? Math.abs(tm.getScalingFactorY()) : 0f;
            float fs = text.getFontSizeInPt();
            if (scaleY > 0.5f && scaleY < 200f && Math.abs(scaleY - fs) > 0.5f && fs <= 1.5f) {
                fs = scaleY;
            }
            if (fs < 4f) {
                fs = Math.max(6f, text.getHeightDir() * 1.25f);
            }
            return Math.min(120f, Math.max(4.5f, fs));
        }

        private static String extractRgbHex(PDColor color) {
            if (color == null) {
                return "000000";
            }
            try {
                int rgb = color.toRGB() & 0xFFFFFF;
                return String.format("%06X", rgb);
            } catch (Exception ignored) {
                return "000000";
            }
        }
    }

    private static List<TextFrame> buildFrames(List<GlyphItem> glyphs) {
        if (glyphs.isEmpty()) {
            return List.of();
        }

        // Group glyphs into visual lines by baseline proximity, allowing small
        // subscript/superscript
        // vertical shifts (up to ~42% of font size) to stay on the same line.
        List<GlyphItem> sorted = new ArrayList<>(glyphs);
        sorted.sort(
                Comparator.comparingDouble((GlyphItem g) -> g.baselineY)
                        .thenComparingDouble(g -> g.x));

        List<List<GlyphItem>> lines = new ArrayList<>();
        for (GlyphItem g : sorted) {
            List<GlyphItem> bestLine = null;
            float bestDiff = Float.MAX_VALUE;
            for (int idx = lines.size() - 1; idx >= Math.max(0, lines.size() - 6); idx--) {
                List<GlyphItem> candidate = lines.get(idx);
                float refY = dominantBaseline(candidate);
                float refSize = dominantFontSize(candidate);
                float tolerance = Math.max(3.2f, refSize * 0.42f);
                float diff = Math.abs(g.baselineY - refY);
                if (diff <= tolerance && diff < bestDiff) {
                    bestDiff = diff;
                    bestLine = candidate;
                }
            }
            if (bestLine != null) {
                bestLine.add(g);
            } else {
                List<GlyphItem> created = new ArrayList<>();
                created.add(g);
                lines.add(created);
            }
        }

        List<TextFrame> frames = new ArrayList<>();
        for (List<GlyphItem> line : lines) {
            line.sort(Comparator.comparingDouble(g -> g.x));
            float refBaseline = dominantBaseline(line);
            float refFontSize = dominantFontSize(line);

            // Split a line into separate horizontal frames when there is a large column/tab gap
            // (e.g. table cells or left/center/right footer columns).
            List<List<GlyphItem>> segments = new ArrayList<>();
            List<GlyphItem> current = new ArrayList<>();
            GlyphItem prev = null;
            for (GlyphItem g : line) {
                if (prev != null) {
                    float gap = g.x - (prev.x + prev.width);
                    float splitGap = Math.max(14f, refFontSize * 1.45f);
                    if (gap > splitGap) {
                        segments.add(current);
                        current = new ArrayList<>();
                    }
                }
                current.add(g);
                prev = g;
            }
            if (!current.isEmpty()) {
                segments.add(current);
            }

            for (List<GlyphItem> seg : segments) {
                TextFrame frame = toTextFrame(seg, refBaseline, refFontSize);
                if (frame != null) {
                    frames.add(frame);
                }
            }
        }
        return frames;
    }

    private static TextFrame toTextFrame(
            List<GlyphItem> seg, float lineBaseline, float lineFontSize) {
        StringBuilder check = new StringBuilder();
        for (GlyphItem g : seg) {
            check.append(g.text);
        }
        if (check.toString().trim().isEmpty()) {
            return null;
        }

        float minX = Float.MAX_VALUE;
        float maxX = 0f;
        float maxFontSize = lineFontSize;
        for (GlyphItem g : seg) {
            minX = Math.min(minX, g.x);
            maxX = Math.max(maxX, g.x + g.width);
            maxFontSize = Math.max(maxFontSize, g.fontSizePt);
        }

        // Convert PDF baseline Y to top-of-frame Y (approximate ascent ~0.82 * fontSize)
        float topY = Math.max(0f, lineBaseline - maxFontSize * 0.84f);
        float widthPt = Math.max(12f, (maxX - minX) + maxFontSize * 0.65f);
        float heightPt = Math.max(maxFontSize * 1.25f, 10f);

        List<StyledRun> runs = new ArrayList<>();
        StringBuilder runBuf = new StringBuilder();
        RunStyle currentStyle = null;
        GlyphItem prev = null;

        for (GlyphItem g : seg) {
            if (prev != null) {
                float gap = g.x - (prev.x + prev.width);
                float spaceThreshold = Math.max(1.8f, prev.fontSizePt * 0.22f);
                if (gap > spaceThreshold && !g.text.startsWith(" ") && !prev.text.endsWith(" ")) {
                    runBuf.append(' ');
                }
            }
            String vertAlign = classifyVertAlign(g, lineBaseline, lineFontSize);
            // If marked as subscript/superscript, Word scales the run automatically when using
            // w:vertAlign, so emit the line's normal font size instead of double-shrinking.
            float emitFontSize =
                    "baseline".equals(vertAlign)
                            ? g.fontSizePt
                            : Math.max(g.fontSizePt, lineFontSize);
            RunStyle style =
                    new RunStyle(
                            g.fontFamily,
                            Math.round(emitFontSize * 2f) / 2f,
                            g.bold,
                            g.italic,
                            g.colorHex,
                            vertAlign);

            if (currentStyle == null) {
                currentStyle = style;
                runBuf.append(g.text);
            } else if (currentStyle.equals(style)) {
                runBuf.append(g.text);
            } else {
                runs.add(new StyledRun(runBuf.toString(), currentStyle));
                runBuf.setLength(0);
                currentStyle = style;
                runBuf.append(g.text);
            }
            prev = g;
        }
        if (currentStyle != null && !runBuf.isEmpty()) {
            runs.add(new StyledRun(runBuf.toString(), currentStyle));
        }

        return new TextFrame(minX, topY, widthPt, heightPt, runs);
    }

    private static String classifyVertAlign(GlyphItem g, float lineBaseline, float lineFontSize) {
        if (g.fontSizePt >= lineFontSize * 0.88f) {
            return "baseline";
        }
        float deltaY = g.baselineY - lineBaseline;
        if (deltaY >= lineFontSize * 0.12f) {
            return "subscript";
        }
        if (deltaY <= -lineFontSize * 0.18f) {
            return "superscript";
        }
        return "baseline";
    }

    private static float dominantBaseline(List<GlyphItem> line) {
        float bestSize = -1f;
        float bestY = line.get(0).baselineY;
        for (GlyphItem g : line) {
            if (!g.text.isBlank() && g.fontSizePt > bestSize) {
                bestSize = g.fontSizePt;
                bestY = g.baselineY;
            }
        }
        return bestY;
    }

    private static float dominantFontSize(List<GlyphItem> line) {
        float max = 10f;
        for (GlyphItem g : line) {
            if (!g.text.isBlank() && g.fontSizePt > max) {
                max = g.fontSizePt;
            }
        }
        return max;
    }

    private static String normalizeFontFamily(String raw) {
        String clean = raw;
        int plus = clean.indexOf('+');
        if (plus >= 0 && plus + 1 < clean.length()) {
            clean = clean.substring(plus + 1);
        }
        String lower = clean.toLowerCase(Locale.ROOT);
        if (lower.contains("times")) {
            return "Times New Roman";
        }
        if (lower.contains("calibri")) {
            return "Calibri";
        }
        if (lower.contains("cambria")) {
            return "Cambria";
        }
        if (lower.contains("arial") || lower.contains("helvetica")) {
            return "Arial";
        }
        if (lower.contains("tahoma")) {
            return "Tahoma";
        }
        if (lower.contains("segoe")) {
            return "Segoe UI";
        }
        if (lower.contains("courier") || lower.contains("consola") || lower.contains("mono")) {
            return "Consolas";
        }
        int dash = clean.indexOf('-');
        if (dash > 0) {
            clean = clean.substring(0, dash);
        }
        return clean.isBlank() ? "Times New Roman" : clean;
    }

    private static boolean isBoldFont(String raw) {
        String lower = raw.toLowerCase(Locale.ROOT);
        return lower.contains("bold") || lower.endsWith("bd") || lower.contains("-bd");
    }

    private static boolean isItalicFont(String raw) {
        String lower = raw.toLowerCase(Locale.ROOT);
        return lower.contains("italic") || lower.contains("oblique");
    }

    private static void writeDocxPackage(List<PageSnapshot> pages, Path outputPath)
            throws IOException {
        try (OutputStream fos = Files.newOutputStream(outputPath);
                ZipOutputStream zip = new ZipOutputStream(fos, UTF_8)) {
            writeZipText(zip, "[Content_Types].xml", buildContentTypesXml());
            writeZipText(zip, "_rels/.rels", buildRootRelsXml());
            writeZipText(zip, "word/_rels/document.xml.rels", buildDocumentRelsXml(pages.size()));
            writeZipText(zip, "word/styles.xml", buildStylesXml());
            writeZipText(zip, "word/document.xml", buildDocumentXml(pages));

            for (PageSnapshot p : pages) {
                ZipEntry imgEntry = new ZipEntry("word/media/page_" + p.pageNumber + ".png");
                zip.putNextEntry(imgEntry);
                zip.write(p.backgroundPng);
                zip.closeEntry();
            }
        }
    }

    private static void writeZipText(ZipOutputStream zip, String name, String content)
            throws IOException {
        zip.putNextEntry(new ZipEntry(name));
        zip.write(content.getBytes(UTF_8));
        zip.closeEntry();
    }

    private static String buildContentTypesXml() {
        return """
                <?xml version="1.0" encoding="UTF-8" standalone="yes"?>
                <Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
                  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
                  <Default Extension="xml" ContentType="application/xml"/>
                  <Default Extension="png" ContentType="image/png"/>
                  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
                  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
                </Types>
                """;
    }

    private static String buildRootRelsXml() {
        return """
                <?xml version="1.0" encoding="UTF-8" standalone="yes"?>
                <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
                  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
                </Relationships>
                """;
    }

    private static String buildDocumentRelsXml(int pageCount) {
        StringBuilder sb = new StringBuilder();
        sb.append("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
        sb.append(
                "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n");
        sb.append(
                "  <Relationship Id=\"rIdStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\n");
        for (int i = 1; i <= pageCount; i++) {
            sb.append("  <Relationship Id=\"rIdImg")
                    .append(i)
                    .append(
                            "\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/page_")
                    .append(i)
                    .append(".png\"/>\n");
        }
        sb.append("</Relationships>\n");
        return sb.toString();
    }

    private static String buildStylesXml() {
        return """
                <?xml version="1.0" encoding="UTF-8" standalone="yes"?>
                <w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
                  <w:docDefaults>
                    <w:rPrDefault>
                      <w:rPr>
                        <w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:cs="Times New Roman"/>
                        <w:sz w:val="24"/>
                        <w:szCs w:val="24"/>
                      </w:rPr>
                    </w:rPrDefault>
                    <w:pPrDefault>
                      <w:pPr>
                        <w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>
                      </w:pPr>
                    </w:pPrDefault>
                  </w:docDefaults>
                  <w:style w:type="paragraph" w:default="1" w:styleId="Normal">
                    <w:name w:val="Normal"/>
                  </w:style>
                </w:styles>
                """;
    }

    private static String buildDocumentXml(List<PageSnapshot> pages) {
        StringBuilder sb = new StringBuilder(pages.size() * 4096);
        sb.append("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
        sb.append(
                "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\""
                        + " xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\""
                        + " xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\""
                        + " xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\""
                        + " xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\n");
        sb.append("<w:body>\n");

        int total = pages.size();
        for (int idx = 0; idx < total; idx++) {
            PageSnapshot p = pages.get(idx);
            boolean isLast = (idx == total - 1);

            // Emit all editable text frames belonging to this page first so they anchor to this
            // section's exact page coordinate origin.
            for (TextFrame frame : p.frames) {
                appendTextFrameParagraph(sb, frame);
            }

            // Emit the page anchor paragraph carrying the full-page background graphic/image
            // (behindDoc="1") and, for non-final pages, the hard section break enforcing exact
            // page size & preventing any domino reflow onto the next page.
            sb.append("<w:p><w:pPr>");
            sb.append(
                    "<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/>");
            if (!isLast) {
                appendSectionProperties(sb, p.widthPt, p.heightPt);
            }
            sb.append("</w:pPr>");
            appendBackgroundImageRun(sb, p.pageNumber, p.widthPt, p.heightPt);
            sb.append("</w:p>\n");
        }

        PageSnapshot last = pages.get(total - 1);
        appendSectionProperties(sb, last.widthPt, last.heightPt);
        sb.append("</w:body>\n</w:document>\n");
        return sb.toString();
    }

    private static void appendSectionProperties(StringBuilder sb, float widthPt, float heightPt) {
        long wTwips = Math.max(1440L, Math.round(widthPt * TWIPS_PER_PT));
        long hTwips = Math.max(1440L, Math.round(heightPt * TWIPS_PER_PT));
        boolean landscape = wTwips > hTwips;
        sb.append("<w:sectPr>");
        sb.append("<w:pgSz w:w=\"").append(wTwips).append("\" w:h=\"").append(hTwips).append("\"");
        if (landscape) {
            sb.append(" w:orient=\"landscape\"");
        }
        sb.append("/>");
        sb.append(
                "<w:pgMar w:top=\"0\" w:right=\"0\" w:bottom=\"0\" w:left=\"0\" w:header=\"0\" w:footer=\"0\" w:gutter=\"0\"/>");
        sb.append("</w:sectPr>");
    }

    private static void appendBackgroundImageRun(
            StringBuilder sb, int pageNum, float widthPt, float heightPt) {
        long cx = Math.max(12_700L, Math.round(widthPt * EMU_PER_PT));
        long cy = Math.max(12_700L, Math.round(heightPt * EMU_PER_PT));
        sb.append("<w:r><w:drawing>");
        sb.append(
                "<wp:anchor distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" simplePos=\"0\" relativeHeight=\"0\" behindDoc=\"1\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"1\">");
        sb.append("<wp:simplePos x=\"0\" y=\"0\"/>");
        sb.append(
                "<wp:positionH relativeFrom=\"page\"><wp:posOffset>0</wp:posOffset></wp:positionH>");
        sb.append(
                "<wp:positionV relativeFrom=\"page\"><wp:posOffset>0</wp:posOffset></wp:positionV>");
        sb.append("<wp:extent cx=\"").append(cx).append("\" cy=\"").append(cy).append("\"/>");
        sb.append("<wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>");
        sb.append("<wp:wrapNone/>");
        sb.append("<wp:docPr id=\"")
                .append(pageNum)
                .append("\" name=\"PageBackground")
                .append(pageNum)
                .append("\"/>");
        sb.append(
                "<wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr>");
        sb.append(
                "<a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">");
        sb.append("<pic:pic>");
        sb.append("<pic:nvPicPr><pic:cNvPr id=\"")
                .append(pageNum)
                .append("\" name=\"page_")
                .append(pageNum)
                .append(".png\"/><pic:cNvPicPr/></pic:nvPicPr>");
        sb.append("<pic:blipFill><a:blip r:embed=\"rIdImg")
                .append(pageNum)
                .append("\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>");
        sb.append("<pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"")
                .append(cx)
                .append("\" cy=\"")
                .append(cy)
                .append(
                        "\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr>");
        sb.append("</pic:pic></a:graphicData></a:graphic>");
        sb.append("</wp:anchor></w:drawing></w:r>");
    }

    private static void appendTextFrameParagraph(StringBuilder sb, TextFrame frame) {
        long xTwips = Math.max(0L, Math.round(frame.xPt * TWIPS_PER_PT));
        long yTwips = Math.max(0L, Math.round(frame.yPt * TWIPS_PER_PT));
        long wTwips = Math.max(240L, Math.round(frame.widthPt * TWIPS_PER_PT));
        long hTwips = Math.max(160L, Math.round(frame.heightPt * TWIPS_PER_PT));

        sb.append("<w:p><w:pPr>");
        sb.append("<w:framePr w:w=\"")
                .append(wTwips)
                .append("\" w:h=\"")
                .append(hTwips)
                .append(
                        "\" w:hRule=\"atLeast\" w:hSpace=\"0\" w:vSpace=\"0\" w:wrap=\"none\" w:hAnchor=\"page\" w:vAnchor=\"page\" w:x=\"")
                .append(xTwips)
                .append("\" w:y=\"")
                .append(yTwips)
                .append("\"/>");
        sb.append("<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/>");
        sb.append("</w:pPr>");

        for (StyledRun run : frame.runs) {
            RunStyle st = run.style;
            int halfPts = Math.max(8, Math.round(st.fontSizePt * 2f));
            sb.append("<w:r><w:rPr>");
            String safeFont = escapeXml(st.fontFamily);
            sb.append("<w:rFonts w:ascii=\"")
                    .append(safeFont)
                    .append("\" w:hAnsi=\"")
                    .append(safeFont)
                    .append("\" w:cs=\"")
                    .append(safeFont)
                    .append("\"/>");
            if (st.bold) {
                sb.append("<w:b/><w:bCs/>");
            }
            if (st.italic) {
                sb.append("<w:i/><w:iCs/>");
            }
            if (!"000000".equals(st.colorHex)) {
                sb.append("<w:color w:val=\"").append(st.colorHex).append("\"/>");
            }
            sb.append("<w:sz w:val=\"").append(halfPts).append("\"/>");
            sb.append("<w:szCs w:val=\"").append(halfPts).append("\"/>");
            if (!"baseline".equals(st.vertAlign)) {
                sb.append("<w:vertAlign w:val=\"").append(st.vertAlign).append("\"/>");
            }
            sb.append("</w:rPr>");
            sb.append("<w:t xml:space=\"preserve\">")
                    .append(escapeXml(stripInvalidXmlChars(run.text)))
                    .append("</w:t></w:r>");
        }
        sb.append("</w:p>\n");
    }

    private static String stripInvalidXmlChars(String s) {
        StringBuilder out = new StringBuilder(s.length());
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == 0x9
                    || c == 0xA
                    || c == 0xD
                    || (c >= 0x20 && c <= 0xD7FF)
                    || (c >= 0xE000 && c <= 0xFFFD)) {
                out.append(c);
            }
        }
        return out.toString();
    }

    private static String escapeXml(String s) {
        StringBuilder out = new StringBuilder(s.length() + 8);
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '&' -> out.append("&amp;");
                case '<' -> out.append("&lt;");
                case '>' -> out.append("&gt;");
                case '"' -> out.append("&quot;");
                case '\'' -> out.append("&apos;");
                default -> out.append(c);
            }
        }
        return out.toString();
    }

    private record GlyphItem(
            String text,
            float x,
            float baselineY,
            float width,
            float height,
            float fontSizePt,
            String fontFamily,
            boolean bold,
            boolean italic,
            String colorHex) {}

    private record RunStyle(
            String fontFamily,
            float fontSizePt,
            boolean bold,
            boolean italic,
            String colorHex,
            String vertAlign) {}

    private record StyledRun(String text, RunStyle style) {}

    private record TextFrame(
            float xPt, float yPt, float widthPt, float heightPt, List<StyledRun> runs) {}

    private record PageSnapshot(
            int pageNumber,
            float widthPt,
            float heightPt,
            byte[] backgroundPng,
            List<TextFrame> frames) {}
}
