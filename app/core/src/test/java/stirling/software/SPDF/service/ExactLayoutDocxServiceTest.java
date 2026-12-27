package stirling.software.SPDF.service;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.*;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.zip.ZipFile;

import org.apache.pdfbox.pdmodel.PDDocument;
import org.apache.pdfbox.pdmodel.PDPage;
import org.apache.pdfbox.pdmodel.PDPageContentStream;
import org.apache.pdfbox.pdmodel.common.PDRectangle;
import org.apache.pdfbox.pdmodel.font.PDType1Font;
import org.apache.pdfbox.pdmodel.font.Standard14Fonts;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class ExactLayoutDocxServiceTest {

    @TempDir Path tempDir;

    @Test
    void convertExactPreservesPerPageSectionsFramesAndBackgroundImages() throws Exception {
        Path outDocx = tempDir.resolve("exact.docx");
        ExactLayoutDocxService service = new ExactLayoutDocxService();

        try (PDDocument doc = new PDDocument()) {
            PDPage p1 = new PDPage(PDRectangle.A4);
            doc.addPage(p1);
            try (PDPageContentStream cs = new PDPageContentStream(doc, p1)) {
                cs.beginText();
                cs.setFont(new PDType1Font(Standard14Fonts.FontName.HELVETICA), 13);
                cs.newLineAtOffset(72, 740);
                cs.showText("PufferFish Exact Layout Page 1");
                cs.endText();
                cs.moveTo(72, 720);
                cs.lineTo(520, 720);
                cs.stroke();
            }

            PDPage p2 =
                    new PDPage(
                            new PDRectangle(PDRectangle.A4.getHeight(), PDRectangle.A4.getWidth()));
            doc.addPage(p2);
            try (PDPageContentStream cs = new PDPageContentStream(doc, p2)) {
                cs.beginText();
                cs.setFont(new PDType1Font(Standard14Fonts.FontName.HELVETICA_BOLD), 14);
                cs.newLineAtOffset(72, 500);
                cs.showText("Landscape Page 2");
                cs.endText();
            }

            service.convertExact(doc, outDocx, false);
        }

        assertTrue(Files.isRegularFile(outDocx));
        assertTrue(Files.size(outDocx) > 1024);

        try (ZipFile zip = new ZipFile(outDocx.toFile())) {
            assertNotNull(zip.getEntry("[Content_Types].xml"));
            assertNotNull(zip.getEntry("word/document.xml"));
            assertNotNull(zip.getEntry("word/media/page_1.png"));
            assertNotNull(zip.getEntry("word/media/page_2.png"));

            String docXml =
                    new String(
                            zip.getInputStream(zip.getEntry("word/document.xml")).readAllBytes(),
                            UTF_8);
            assertTrue(docXml.contains("PufferFish Exact Layout Page 1"));
            assertTrue(docXml.contains("Landscape Page 2"));
            assertTrue(docXml.contains("w:framePr"));
            assertTrue(docXml.contains("w:orient=\"landscape\""));
        }
    }

    @Test
    void convertExactImageOnlyProducesCleanImageLockedDocx() throws Exception {
        Path outDocx = tempDir.resolve("image_locked.docx");
        ExactLayoutDocxService service = new ExactLayoutDocxService();

        try (PDDocument doc = new PDDocument()) {
            doc.addPage(new PDPage(PDRectangle.A4));
            service.convertExact(doc, outDocx, true);
        }

        try (ZipFile zip = new ZipFile(outDocx.toFile())) {
            assertNotNull(zip.getEntry("word/media/page_1.png"));
            String docXml =
                    new String(
                            zip.getInputStream(zip.getEntry("word/document.xml")).readAllBytes(),
                            UTF_8);
            assertFalse(docXml.contains("w:framePr"));
            assertTrue(docXml.contains("behindDoc=\"1\""));
        }
    }
}
