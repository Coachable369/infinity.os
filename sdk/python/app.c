#define PY_SSIZE_T_CLEAN
#include "Python.h"
#include <infinity/app.h>

// ------------------------=
// FUNC: checked
// DESC: Preserves native authorization and contract failures as Python exceptions.
// ------------------=
static PyObject *checked(int value) {
    if(value>=0) return PyLong_FromLong(value);
    PyErr_Format(PyExc_OSError,"Native application operation rejected (%d)",value);
    return NULL;
}
// ------------------------=
// FUNC: window
// DESC: Opens the native themed application window with SDK bounds and session ownership.
// ------------------=
static PyObject *window(PyObject *self,PyObject *args) {
    (void)self;const char *title;int width,height;
    if(!PyArg_ParseTuple(args,"sii",&title,&width,&height))return NULL;
    return checked(app_window(title,width,height));
}
// ------------------------=
// FUNC: element
// DESC: Creates a real UIKit label, display or button with a stable application ID.
// ------------------=
static PyObject *element(PyObject *self,PyObject *args) {
    (void)self;const char *label;int kind,id,x,y,w,h;
    if(!PyArg_ParseTuple(args,"iiiiiis",&kind,&id,&x,&y,&w,&h,&label))return NULL;
    if(kind<1||kind>3){PyErr_SetString(PyExc_ValueError,"Unsupported UIKit element kind");return NULL;}
    return checked(infinity_app_element(id,kind,x,y,w,h,label));
}
// ------------------------=
// FUNC: state
// DESC: Stages an observable app state without granting autonomous AI execution.
// ------------------=
static PyObject *state(PyObject *self,PyObject *args) {
    (void)self;int ai_turn,terminal;const char *text;
    if(!PyArg_ParseTuple(args,"pps",&ai_turn,&terminal,&text))return NULL;
    return checked(app_state(ai_turn,terminal,text));
}
// ------------------------=
// FUNC: choice
// DESC: Publishes a reversible legal action which still requires native capability authorization on execution.
// ------------------=
static PyObject *choice(PyObject *self,PyObject *args) {
    (void)self;int id,a=0,b=0,c=0,d=0;const char *action,*label;
    if(!PyArg_ParseTuple(args,"iss|iiii",&id,&action,&label,&a,&b,&c,&d))return NULL;
    return checked(app_choice(id,action,label,a,b,c,d));
}
// ------------------------=
// FUNC: text_action
// DESC: Offers the same bounded typed text-edit action contract as native C apps.
// ------------------=
static PyObject *text_action(PyObject *self,PyObject *args) {
    (void)self;int id,minimum,maximum;const char *action,*label,*parameter,*text_name;
    if(!PyArg_ParseTuple(args,"isssiis",&id,&action,&label,&parameter,&minimum,&maximum,&text_name))return NULL;
    return checked(app_text_action(id,action,label,parameter,minimum,maximum,text_name));
}
// ------------------------=
// FUNC: publish
// DESC: Commits one coherent state and action revision to the existing discoverable application registry.
// ------------------=
static PyObject *publish(PyObject *self,PyObject *unused) {
    (void)self;(void)unused;return checked(app_publish());
}
// ------------------------=
// FUNC: event
// DESC: Delivers real pointer or authorized AI events using the shared checked native event ABI.
// ------------------=
static PyObject *event(PyObject *self,PyObject *unused) {
    (void)self;(void)unused;AppEvent e;int value=app_event(&e);
    if(value<0)return checked(value);if(!value)Py_RETURN_NONE;
    return Py_BuildValue("{s:i,s:i,s:L,s:L,s:L,s:L,s:K,s:s}","kind",e.kind,"id",e.id,
        "a",(long long)e.a,"b",(long long)e.b,"c",(long long)e.c,"d",(long long)e.d,
        "token",(unsigned long long)e.token,"text",e.text);
}
// ------------------------=
// FUNC: done
// DESC: Acknowledges an actual AI receipt only after the caller has published its updated state.
// ------------------=
static PyObject *done(PyObject *self,PyObject *args) {
    (void)self;unsigned long long token;int applied;
    if(!PyArg_ParseTuple(args,"Kp",&token,&applied))return NULL;
    AppEvent e={0};e.kind=APP_AI;e.token=token;return checked(app_done(&e,applied));
}
// ------------------------=
// FUNC: yield_native
// DESC: Yields to the existing native scheduler without blocking the voice or desktop event loop.
// ------------------=
static PyObject *yield_native(PyObject *self,PyObject *unused) {
    (void)self;(void)unused;app_yield();Py_RETURN_NONE;
}
// ------------------------=
// FUNC: inspector_prompt
// DESC: Ask the active InfinityCode session to open a reviewable desktop assistant draft.
// ------------------=
static PyObject *inspector_prompt(PyObject *self, PyObject *args) {
    const char *prompt;
    Py_ssize_t length;
    (void)self;
    if (!PyArg_ParseTuple(args,"s#",&prompt,&length)) return NULL;
    return checked(infinity_system_call(0x12fb,(uintptr_t)prompt,length,0,0,0,0));
}
// ------------------------=
// FUNC: memory_request
// DESC: Calls the private memory browser service using an output buffer owned by this process.
// ------------------=
static PyObject *memory_request(PyObject *self, PyObject *args) {
    unsigned long long id;
    unsigned int action, category;
    const char *text;
    Py_ssize_t length;
    char result[4096];
    (void)self;
    if (!PyArg_ParseTuple(args, "IKIs#", &action, &id, &category, &text, &length)) return NULL;
    int64_t rc = infinity_system_call(0x12f8, action, id, category,
        (uintptr_t)text, length, (uintptr_t)result);
    if (rc < 0 || rc > sizeof(result)) {
        PyErr_Format(PyExc_OSError, "Memory operation failed (%lld)", (long long)rc);
        return NULL;
    }
    return PyBytes_FromStringAndSize(result, rc);
}
// ------------------------=
// FUNC: fabric_request
// DESC: Calls authenticated Fabric management with numeric limits and a bounded process-owned result buffer.
// ------------------=
static PyObject *fabric_request(PyObject *self, PyObject *args) {
    unsigned long long action, revision=0, enabled=0, memory=0, packed=0;
    char result[16384]; (void)self;
    if (!PyArg_ParseTuple(args, "K|KKKK", &action, &revision, &enabled, &memory, &packed)) return NULL;
    int64_t rc = infinity_system_call(0x12f9, action, revision, enabled, memory, packed, (uintptr_t)result);
    if (rc < 0 || rc > sizeof(result)) {
        PyErr_Format(PyExc_OSError, "Fabric operation failed (%lld)", (long long)rc); return NULL;
    }
    return PyBytes_FromStringAndSize(result, rc);
}
// ------------------------=
// FUNC: fabric_node_request
// DESC: Sends an exact peer identity and pairing handle to the authenticated native Fabric broker.
// ------------------=
static PyObject *fabric_node_request(PyObject *self, PyObject *args) {
    unsigned long long action, handle=0, value=0; const char *peer; Py_ssize_t length;
    unsigned char id[32]; char result[16384]; (void)self;
    if (!PyArg_ParseTuple(args,"Ks#|KK",&action,&peer,&length,&handle,&value)) return NULL;
    if(length!=64) { PyErr_SetString(PyExc_ValueError,"Expected a complete node identity"); return NULL; }
    for(int i=0;i<32;i++) {
        unsigned byte=0;
        for(int j=0;j<2;j++) { char c=peer[i*2+j]; int n=c>='0'&&c<='9'?c-'0':c>='a'&&c<='f'?c-'a'+10:-1;
            if(n<0) { PyErr_SetString(PyExc_ValueError,"Invalid node identity"); return NULL; } byte=(byte<<4)|n; }
        id[i]=(unsigned char)byte;
    }
    int64_t rc=infinity_system_call(0x12fa,action,(uintptr_t)id,handle,value,0,(uintptr_t)result);
    if(rc<0 || rc>sizeof(result)) { PyErr_Format(PyExc_OSError,"Node operation failed (%lld)",(long long)rc); return NULL; }
    return PyBytes_FromStringAndSize(result,rc);
}
static PyMethodDef methods[]={
    {"inspector_prompt",inspector_prompt,METH_VARARGS,NULL},
    {"memory_request",memory_request,METH_VARARGS,NULL},
    {"fabric_request",fabric_request,METH_VARARGS,NULL},
    {"fabric_node_request",fabric_node_request,METH_VARARGS,NULL},
    {"window",window,METH_VARARGS,NULL},{"element",element,METH_VARARGS,NULL},
    {"state",state,METH_VARARGS,NULL},{"choice",choice,METH_VARARGS,NULL},
    {"text_action",text_action,METH_VARARGS,NULL},{"publish",publish,METH_NOARGS,NULL},
    {"event",event,METH_NOARGS,NULL},{"done",done,METH_VARARGS,NULL},
    {"yield_native",yield_native,METH_NOARGS,NULL},{NULL,NULL,0,NULL}
};
static struct PyModuleDef module={PyModuleDef_HEAD_INIT,"_infinity_app",NULL,-1,methods};
// ------------------------=
// FUNC: PyInit__infinity_app
// DESC: Exposes genuine UIKit and application interaction hooks without a second execution framework.
// ------------------=
PyMODINIT_FUNC PyInit__infinity_app(void){return PyModule_Create(&module);}
