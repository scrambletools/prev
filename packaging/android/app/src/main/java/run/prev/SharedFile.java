package run.prev;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;

/** Lets the app the person chose read the copy that prev shares. */
public final class SharedFile extends ContentProvider {
    /** Each window of prev's has a folder of its own among prev's own files. */
    private static final String SHARED = "opened(-\\d+)?/shared-.*";

    static Uri address(Context context, String path, String type) throws IOException {
        String whole = context.getFilesDir().getCanonicalPath();
        String inside = new File(path).getCanonicalPath().substring(whole.length());
        return new Uri.Builder()
                .scheme("content")
                .authority(context.getPackageName() + ".shared")
                .path(inside)
                .appendQueryParameter("type", type)
                .build();
    }

    private File file(Uri address) throws FileNotFoundException {
        try {
            File folder = getContext().getFilesDir().getCanonicalFile();
            File file = new File(folder, address.getPath()).getCanonicalFile();
            String whole = folder.getPath() + "/";
            String path = file.getPath();
            if (path.startsWith(whole) && path.substring(whole.length()).matches(SHARED)) {
                return file;
            }
        } catch (IOException error) {
            // As below.
        }
        throw new FileNotFoundException();
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri address, String mode) throws FileNotFoundException {
        return ParcelFileDescriptor.open(file(address), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri address) {
        return address.getQueryParameter("type");
    }

    @Override
    public Cursor query(Uri address, String[] wanted, String where, String[] values, String order) {
        String[] columns = {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
        MatrixCursor rows = new MatrixCursor(columns);
        try {
            File file = file(address);
            rows.addRow(new Object[] {file.getName(), file.length()});
        } catch (FileNotFoundException error) {
            return rows;
        }
        return rows;
    }

    @Override
    public Uri insert(Uri address, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri address, String where, String[] values) {
        return 0;
    }

    @Override
    public int update(Uri address, ContentValues values, String where, String[] of) {
        return 0;
    }
}
