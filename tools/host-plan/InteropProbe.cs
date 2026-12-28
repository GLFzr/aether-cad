// Compile-only signature probe. No add-in registration, activation or COM calls at runtime.
using SolidWorks.Interop.sldworks;
using SolidWorks.Interop.swpublished;
using SolidWorks.Interop.swconst;
using System.Runtime.InteropServices;
[ComVisible(false)]
internal sealed class InteropProbe : ISwAddin {
    public bool ConnectToSW(object app, int cookie) => false;
    public bool DisconnectFromSW() => true;
    internal static string Identity(ISldWorks app, IModelDoc2 doc) {
        int type = (int)swDocumentTypes_e.swDocPART;
        return string.Join("/", app.RevisionNumber(), app.GetProcessID(), type, doc.GetSaveFlag(),
          doc.GetUpdateStamp(), doc.GetPathName(), doc.ConfigurationManager.ActiveConfiguration.Name);
    }
}
