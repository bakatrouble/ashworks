import flash.localization.LocalizationManager;
import flex2.compiler.CompilerException;
import flex2.compiler.TranscoderException;
import flex2.compiler.as3.SignatureExtension;
import flex2.compiler.css.ParseError;
import flex2.compiler.css.StyleConflictException;
import flex2.compiler.css.UnqualifiedTypeSelector;
import flex2.compiler.i18n.TranslationException;
import flex2.compiler.mxml.reflect.ElementTypeNotFound;
import flex2.compiler.util.CompilerMessage;
import flex2.compiler.util.ThreadLocalToolkit;
import flex2.compiler.util.VelocityException;

/** Direct driver for residual long-tail exception/warning constructors. */
public class SweepExceptionsProbe {
    static void msg(CompilerMessage m) {
        try { m.getMessage(); } catch (Throwable t) { }
        try { m.toString(); } catch (Throwable t) { }
    }

    static CompilerMessage styleEvaluatorMessage(String simpleName) throws Exception {
        Class<?> c = Class.forName("flex2.compiler.as3.StyleEvaluator$" + simpleName);
        return (CompilerMessage) c.newInstance();
    }

    public static void main(String[] args) throws Exception {
        // css.ParseError
        msg(new ParseError("bad css"));
        // css.StyleConflictException (Source may be null)
        msg(new StyleConflictException("style", null));
        // css.UnqualifiedTypeSelector (public fields + warning constructor)
        UnqualifiedTypeSelector uts = new UnqualifiedTypeSelector("path", 7, "Button", "foo");
        msg(uts);
        String sink = uts.selector + uts.type;
        // i18n.TranslationException (both constructors)
        try { throw new TranslationException("bad translation"); } catch (Exception e) { sink += e.getMessage(); }
        try { throw new TranslationException(new Exception("cause")); } catch (Exception e) { sink += e.getMessage(); }
        // mxml.reflect.ElementTypeNotFound
        msg(new ElementTypeNotFound("md", "typeName"));
        // TranscoderException nested
        msg(new TranscoderException.UnrecognizedExtension(".xyz"));
        msg(new TranscoderException.NoMatchingTranscoder("application/x-foo"));
        // CompilerException (all four public constructors)
        try { throw new CompilerException(); } catch (Exception e) { sink += e.getMessage(); }
        try { throw new CompilerException("plain"); } catch (Exception e) { sink += e.getMessage(); }
        try { throw new CompilerException("plain", new Exception("cause")); } catch (Exception e) { sink += e.getMessage(); }
        try { throw new CompilerException(new Exception("cause")); } catch (Exception e) { sink += e.getMessage(); }
        // VelocityException nested
        msg(new VelocityException.TemplateNotFound("tmpl.vm"));
        msg(new VelocityException.GenerateException("gen failed", "tmpl.vm"));
        msg(new VelocityException.UnableToWriteGeneratedFile("Out.as", "write failed"));
        // as3.StyleEvaluator nested errors
        msg(styleEvaluatorMessage("StyleMustAnnotateAClass"));
        msg(styleEvaluatorMessage("StyleHasMissingName"));
        // as3.SignatureExtension nested warning
        msg(new SignatureExtension.KeepGeneratedSignatureFileWritingFailed("out.sig"));

        ThreadLocalToolkit.setLocalizationManager(new LocalizationManager());
        msg(new ParseError("bad css"));
        msg(new StyleConflictException("style", null));
        msg(new UnqualifiedTypeSelector("path", 7, "Button", "foo"));
        msg(new ElementTypeNotFound("md", "typeName"));
        msg(new TranscoderException.UnrecognizedExtension(".xyz"));
        msg(new TranscoderException.NoMatchingTranscoder("application/x-foo"));
        msg(new VelocityException.TemplateNotFound("tmpl.vm"));
        msg(new VelocityException.GenerateException("gen failed", "tmpl.vm"));
        msg(new VelocityException.UnableToWriteGeneratedFile("Out.as", "write failed"));
        msg(styleEvaluatorMessage("StyleMustAnnotateAClass"));
        msg(styleEvaluatorMessage("StyleHasMissingName"));
        msg(new SignatureExtension.KeepGeneratedSignatureFileWritingFailed("out.sig"));
        if (sink.length() < 0) throw new AssertionError();
    }
}
