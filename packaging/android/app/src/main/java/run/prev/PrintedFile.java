package run.prev;

import android.content.Context;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import android.print.PrintManager;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/** Gives Android's print dialog a PDF as it is. */
final class PrintedFile extends PrintDocumentAdapter {
    private final String path;
    private final String title;

    private PrintedFile(String path, String title) {
        this.path = path;
        this.title = title;
    }

    static void print(Context activity, String path, String title) {
        activity.getSystemService(PrintManager.class)
                .print(title, new PrintedFile(path, title), null);
    }

    @Override
    public void onLayout(
            PrintAttributes before,
            PrintAttributes after,
            CancellationSignal cancelled,
            LayoutResultCallback done,
            Bundle extras) {
        done.onLayoutFinished(new PrintDocumentInfo.Builder(title).build(), !after.equals(before));
    }

    @Override
    public void onWrite(
            PageRange[] pages,
            ParcelFileDescriptor to,
            CancellationSignal cancelled,
            WriteResultCallback done) {
        try (InputStream from = new FileInputStream(path);
                OutputStream into = new FileOutputStream(to.getFileDescriptor())) {
            byte[] some = new byte[1 << 16];
            for (int read = from.read(some); read >= 0; read = from.read(some)) {
                into.write(some, 0, read);
            }
            done.onWriteFinished(new PageRange[] {PageRange.ALL_PAGES});
        } catch (IOException error) {
            done.onWriteFailed(error.getLocalizedMessage());
        }
    }
}
