import flash.localization.LocalizationManager;
import flex2.compiler.config.ConfigurationException;
import flex2.compiler.util.ThreadLocalToolkit;

/** Instantiate every ConfigurationException subclass and drive its message API. */
public class ConfigExceptionsProbe {
    static ConfigurationException[] all() {
        String v = "var", s = "cfg.xml";
        int l = 7;
        return new ConfigurationException[] {
            new ConfigurationException("plain message"),
            new ConfigurationException(""),
            new ConfigurationException(v, s, l),
            new ConfigurationException.UnknownVariable(v, s, l),
            new ConfigurationException.IllegalMultipleSet(v, s, l),
            new ConfigurationException.UnexpectedDefaults(v, s, l),
            new ConfigurationException.InterspersedDefaults(v, s, l),
            new ConfigurationException.AmbiguousParse("default", v, s, l),
            new ConfigurationException.Token("id", "token", v, s, l),
            new ConfigurationException.IncorrectArgumentCount(2, 1, v, s, l),
            new ConfigurationException.VariableMissingRequirement("req", v, s, l),
            new ConfigurationException.MissingRequirement("req", v, s, l),
            new ConfigurationException.OtherThrowable(new Exception("x"), v, s, l),
            new ConfigurationException.BadValue("bad", v, s, l),
            new ConfigurationException.TypeMismatch("Boolean", "bad", v, s, l),
            new ConfigurationException.ConfigurationIOError("p", v, s, l),
            new ConfigurationException.IOError("p"),
            new ConfigurationException.NotDirectory("p", v, s, l),
            new ConfigurationException.NotAFile("p", v, s, l),
            new ConfigurationException.NotADirectory("p", v, s, l),
            new ConfigurationException.UnexpectedElement("found", s, l),
            new ConfigurationException.IncorrectElement("expected", "found", s, l),
            new ConfigurationException.UnexpectedCDATA(s, l),
            new ConfigurationException.MissingArgument("arg", v, s, l),
            new ConfigurationException.UnexpectedArgument("expected", "arg", v, s, l),
            new ConfigurationException.BadAppendValue(v, s, l),
            new ConfigurationException.BadVersion("4.0", v),
            new ConfigurationException.FileTooBig("p", v, s, l),
            new ConfigurationException.BadDefinition("arg", v, s, l),
            new ConfigurationException.BadFrameParameters(v, s, l),
            new ConfigurationException.GreaterThanZero(v, s, l),
            new ConfigurationException.MustSpecifyTarget(v, s, l),
            new ConfigurationException.NoSwcInputs(v, s, l),
            new ConfigurationException.OnlyOneSource(v, s, l),
            new ConfigurationException.CouldNotCreateConfig(v, s, l),
            new ConfigurationException.BadMetadataCombo(v, s, l),
            new ConfigurationException.IllegalDimensions(1, 2, v, s, l),
            new ConfigurationException.CannotOpen("p", v, s, l),
            new ConfigurationException.UnknownNamespace("ns", v, s, l),
            new ConfigurationException.DirectoryNotEmpty("p", v, s, l),
            new ConfigurationException.RedundantFile("p", v, s, l),
            new ConfigurationException.ObsoleteVariable("replacement", v, s, l),
            new ConfigurationException.NoASDocInputs(),
            new ConfigurationException.BadExcludeDependencies(),
            new ConfigurationException.NamespaceMissingManifest(v, s, l),
            new ConfigurationException.ToolsLocaleNotAvailable(v, s, l),
            new ConfigurationException.MissingIncludeClasses(),
            new ConfigurationException.SwcDoesNotHaveRslData("swc", v, s, l),
            new ConfigurationException.BadApplicationDomainValue("swc", "arg", v, s, l)
        };
    }

    static void drive(ConfigurationException[] list) {
        for (ConfigurationException e : list) {
            e.getLevel(); e.getPath(); e.setPath("other.xml"); e.getPath();
            e.getLine(); e.setLine(9); e.getLine();
            e.getColumn(); e.setColumn(3);
            e.getExceptionDetail(); e.isPathAvailable();
            e.getMessage(); e.toString();
        }
    }

    public static void main(String[] args) {
        ConfigurationException[] list = all();
        drive(list);  // no localization manager: getMessage() null branch
        ThreadLocalToolkit.setLocalizationManager(new LocalizationManager());
        drive(list);  // localization manager present: localized branch
    }
}
