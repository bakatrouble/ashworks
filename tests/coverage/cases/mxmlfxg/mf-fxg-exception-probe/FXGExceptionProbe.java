import com.adobe.fxg.FXGException;

import java.util.Locale;

/** Direct exercise of every FXGException constructor and message accessor. */
public class FXGExceptionProbe {
    static void call(Runnable r) {
        try { r.run(); } catch (Throwable t) { /* message resolution needs no bundle */ }
    }

    public static void main(String[] args) {
        final Throwable cause = new IllegalStateException("cause");
        FXGException[] xs = {
            new FXGException(),
            new FXGException(cause),
            new FXGException("message", cause, "a", "b"),
            new FXGException("message", "a"),
            new FXGException(3, 4),
            new FXGException(5, 6, cause),
            new FXGException(7, 8, "message", cause, "a"),
            new FXGException(9, 10, "message", "a")
        };
        for (final FXGException x : xs) {
            call(new Runnable() { public void run() { x.getMessage(); } });
            call(new Runnable() { public void run() { x.getLocalizedMessage(); } });
            call(new Runnable() { public void run() { x.getLocalizedMessage(Locale.US); } });
            x.getLineNumber();
            x.getColumnNumber();
        }
        System.out.println("fxg-exceptions=" + xs.length);
    }
}
