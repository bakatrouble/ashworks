import flash.localization.LocalizationManager;
import flex2.compiler.util.ThreadLocalToolkit;
import flex2.linker.LinkerException;

/** Instantiate every LinkerException subclass and drive its message API. */
public class LinkerExceptionsProbe {
    static LinkerException[] all() {
        return new LinkerException[] {
            new LinkerException(),
            new LinkerException.DependencyException("sym"),
            new LinkerException.CircularReferenceException("script"),
            new LinkerException.DuplicateSymbolException("sym"),
            new LinkerException.MultipleDefinitionsException("sym", "loc1", "loc2"),
            new LinkerException.UndefinedSymbolException("sym"),
            new LinkerException.PartialExternsException("script", "sym", "ext"),
            new LinkerException.LinkingFailed(),
            new LinkerException.UnableToWriteLinkReport("report.xml"),
            new LinkerException.UnableToWriteResourceBundleList("bundles.txt")
        };
    }

    static void drive(LinkerException[] list) {
        for (LinkerException e : list) {
            e.getLevel(); e.getPath(); e.setPath("p"); e.getPath();
            e.getLine(); e.setLine(2);
            e.getColumn(); e.setColumn(4);
            e.getExceptionDetail(); e.isPathAvailable();
            e.getMessage(); e.toString();
        }
        ((LinkerException.DependencyException) list[1]).getSymbol();
    }

    public static void main(String[] args) {
        LinkerException[] list = all();
        drive(list);  // no localization manager
        ThreadLocalToolkit.setLocalizationManager(new LocalizationManager());
        drive(list);  // with localization manager
    }
}
