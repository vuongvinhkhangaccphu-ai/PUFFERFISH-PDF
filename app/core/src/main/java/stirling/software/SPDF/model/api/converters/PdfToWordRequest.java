package stirling.software.SPDF.model.api.converters;

import io.swagger.v3.oas.annotations.media.Schema;

import lombok.Data;
import lombok.EqualsAndHashCode;

import stirling.software.common.model.api.PDFFile;

@Data
@EqualsAndHashCode(callSuper = true)
public class PdfToWordRequest extends PDFFile {

    @Schema(
            description = "The output Word document format",
            requiredMode = Schema.RequiredMode.REQUIRED,
            allowableValues = {"docx", "odt"})
    private String outputFormat;

    @Schema(
            description =
                    "Layout preservation mode for DOCX output: "
                            + "'flow' (standard editable paragraphs), "
                            + "'exact' (anti-page-jump exact coordinate frames + vector/graphic background), "
                            + "'word_com' (local Microsoft Word engine on Windows), "
                            + "'exact_image' (pixel-locked page images in DOCX).",
            defaultValue = "flow",
            allowableValues = {"flow", "exact", "word_com", "exact_image"})
    private String layoutMode = "flow";
}
